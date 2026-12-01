//! Provider defaults and application-owned service customization.

use laravel::testing::{MakesConsoleRequests, RunsJobs};
use spatie_backup::{Config, commands::BackupManager, service_provider};
use std::{fs, io::Read};
use tokio::sync::Mutex;

fn application() -> laravel::Application {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("source.txt"), "application-root data").unwrap();
    let path = root.path().to_str().unwrap().to_owned();
    laravel::Application::configure()
        .for_testing(root.path())
        .with_envs([
            ("APP_BASE_PATH", path.as_str()),
            ("APP_NAME", "Invoices"),
            ("APP_ENV", "staging"),
            ("BACKUP_ARCHIVE_PASSWORD", "archive-secret"),
        ])
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_services(move |services| {
            services.instance(root);
        })
        .create()
}

#[laravel::test(app = application)]
async fn provider_reads_environment_and_relative_paths_use_the_application_root(
    app: laravel::Application,
) {
    let config = laravel::config();
    let backup = config.section::<Config>();
    assert!(!format!("{backup:?}").contains("archive-secret"));
    assert_eq!(backup.backup.name, "Invoices");
    assert_eq!(backup.monitor_backups[0].name, "Invoices");
    assert_eq!(backup.backup.source.databases, None);
    assert_eq!(backup.notifications.application_name, None);
    let manager = app.resolve::<Mutex<BackupManager>>().await;
    let manager = manager.lock().await;
    assert_eq!(
        manager.config.backup.source.databases.as_deref(),
        Some(std::slice::from_ref(&config.database.default))
    );
    assert_eq!(
        manager.config.notifications.application_name.as_deref(),
        Some("Invoices (staging)")
    );
    assert_eq!(backup.backup.password.as_deref(), Some("archive-secret"));
    let disk = laravel::storage::fake("local").unwrap();
    let mut alternate = backup.clone();
    alternate.backup.source.files.include = vec!["source.txt".into()];
    alternate.backup.source.files.relative_path = Some(".".into());
    let path = config.app.base_path.join("alternate.json");
    fs::write(&path, serde_json::to_vec(&alternate).unwrap()).unwrap();
    app.command_args([
        std::ffi::OsString::from("backup:run"),
        "--only-files".into(),
        "--config".into(),
        path.into_os_string(),
        "--filename".into(),
        "root.zip".into(),
        "--disable-notifications".into(),
    ])
    .await
    .assert_successful();
    disk.assert_exists("Invoices/root.zip").await;
    let bytes = laravel::storage::disk("local")
        .unwrap()
        .get("Invoices/root.zip")
        .await
        .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut restored = String::new();
    zip.by_name_decrypt("source.txt", b"archive-secret")
        .unwrap()
        .read_to_string(&mut restored)
        .unwrap();
    assert_eq!(restored, "application-root data");
    assert_eq!(
        fs::read_dir(config.app.base_path.join("storage/app/backup-temp"))
            .unwrap()
            .count(),
        0
    );
}

fn customized_application() -> laravel::Application {
    laravel::Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(|config, _| {
            let backup = config.section_mut::<Config>();
            backup.backup.name = "custom".into();
        })
        .with_services(|services| {
            services.bind(async |_| {
                let mut manager = BackupManager::from_framework()?;
                manager.cleanup_strategy = Some(Box::new(KeepEverything));
                Ok(Mutex::new(manager))
            });
        })
        .create()
}

struct KeepEverything;
impl spatie_backup::cleanup::CleanupStrategy for KeepEverything {
    fn deletions(
        &self,
        _: &spatie_backup::BackupCollection,
        _: chrono::DateTime<chrono::Utc>,
        _: chrono_tz::Tz,
    ) -> spatie_backup::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

#[derive(laravel::queue::Queueable)]
struct CustomCleanup;

#[laravel::queue::job(queue = "application-backups", tries = 3)]
impl CustomCleanup {
    async fn handle(
        self,
        manager: laravel::container::Inject<Mutex<BackupManager>>,
    ) -> laravel::Result<()> {
        manager
            .lock()
            .await
            .execute(
                &spatie_backup::commands::BackupCommand::Clean {
                    common: spatie_backup::commands::CommonOptions {
                        disable_notifications: true,
                        ..Default::default()
                    },
                },
                chrono::Utc::now(),
            )
            .await?;
        Ok(())
    }
}

// PHP's cleanup.strategy override must reach the real console command, not just a resolved test value.
#[laravel::test(app = customized_application)]
async fn application_bindings_override_the_transient_manager_and_cleanup_strategy(
    app: laravel::Application,
) {
    let disk = laravel::storage::fake("local").unwrap();
    laravel::storage::disk("local")
        .unwrap()
        .put("custom/2000-01-01-00-00-00.zip", "old")
        .await
        .unwrap();
    laravel::storage::disk("local")
        .unwrap()
        .put("custom/2026-01-01-00-00-00.zip", "newer")
        .await
        .unwrap();
    app.command("backup:clean --disable-notifications")
        .await
        .assert_successful();
    let queue = laravel::queue::fake();
    CustomCleanup
        .dispatch()
        .on_connection("sync")
        .on_queue("priority-backups")
        .await
        .unwrap();
    queue.assert_pushed_where::<CustomCleanup>(|job| {
        job.queue() == "priority-backups" && job.connection() == "sync"
    });
    drop(queue);
    app.job(CustomCleanup).await.assert_succeeded();
    disk.assert_exists("custom/2000-01-01-00-00-00.zip").await;
    let first = app.resolve::<Mutex<BackupManager>>().await;
    first.lock().await.config.backup.name = "mutated".into();
    let second = app.resolve::<Mutex<BackupManager>>().await;
    assert_eq!(second.lock().await.config.backup.name, "custom");
}

fn final_config_application() -> laravel::Application {
    laravel::Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(|config, _| {
            config.database.default = "reporting".into();
            config.database.add_connection(
                "reporting",
                laravel::config::database::ConnectionConfig::new("postgres://localhost/reports"),
            );
            config.app.name = "Final application".into();
            config.app.env = laravel::config::app::Environment::Staging;
        })
        .create()
}

#[laravel::test(app = final_config_application)]
async fn manager_inherits_the_final_application_database(app: laravel::Application) {
    let manager = app.resolve::<Mutex<BackupManager>>().await;
    assert_eq!(
        manager.lock().await.config.backup.source.databases,
        Some(vec!["reporting".into()])
    );
}

#[laravel::test(app = final_config_application)]
async fn manager_inherits_the_final_notification_label(app: laravel::Application) {
    let manager = app.resolve::<Mutex<BackupManager>>().await;
    assert_eq!(
        manager
            .lock()
            .await
            .config
            .notifications
            .application_name
            .as_deref(),
        Some("Final application (staging)")
    );
}

#[laravel::test(app = application)]
async fn console_archive_dates_retention_and_health_follow_the_application_clock(
    app: laravel::Application,
) {
    app.travel_to(
        "2004-03-02T01:02:03Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    let disk = laravel::storage::fake("local").unwrap();
    laravel::storage::disk("local")
        .unwrap()
        .put("Invoices/2004-03-01-00-00-00.zip", "older backup")
        .await
        .unwrap();
    app.command("backup:run --only-files --disable-notifications")
        .await
        .assert_successful();
    disk.assert_exists("Invoices/2004-03-02-01-02-03.zip").await;
    app.command("backup:clean --disable-notifications")
        .await
        .assert_successful();
    disk.assert_exists("Invoices/2004-03-01-00-00-00.zip").await;
    app.command("backup:monitor --disable-notifications")
        .await
        .assert_successful();
    app.command("backup:list --disable-notifications")
        .await
        .assert_successful()
        .assert_output_missing("MaximumAgeInDays");
    app.travel_to(
        "2004-03-03T01:02:03Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    app.command("backup:monitor --disable-notifications")
        .await
        .assert_exit_code(1)
        .assert_output_contains("MaximumAgeInDays");
}

#[laravel::test]
async fn explicit_database_and_notification_overrides_are_preserved() {
    for (databases, label) in [
        (vec![], ""),
        (vec!["postgres".into()], "Laravel (testing)"),
        (
            vec!["archive".into(), "reporting".into()],
            "Explicit application",
        ),
    ] {
        let config: Config = serde_json::from_value(serde_json::json!({
            "backup": {"source": {"databases": databases}},
            "notifications": {"application_name": label},
        }))
        .unwrap();
        let app = laravel::Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_providers(|providers| {
                providers.add(service_provider());
            })
            .with_config(move |framework, _| {
                framework.database.default = "reporting".into();
                framework.app.name = "Final application".into();
                framework.set(config);
            })
            .create();
        app.scope(async || {
            let manager = BackupManager::from_framework().unwrap();
            assert_eq!(manager.config.backup.source.databases, Some(databases));
            assert_eq!(
                manager.config.notifications.application_name.as_deref(),
                Some(label)
            );
        })
        .await;
    }
}
