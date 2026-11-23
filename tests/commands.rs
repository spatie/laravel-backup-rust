use chrono::{TimeZone, Utc};
use clap::Parser;
use spatie_backup::{
    BackupServiceProvider, Config, Lifecycle, Result, Storage,
    commands::{BackupManager, Cli},
    notifications::EventHandler,
};
use spatie_laravel_contracts::scheduling::{ScheduledCommand, Scheduler};
use spatie_laravel_contracts::{Runtime, ServiceProvider, instance, locking::AtomicLocks};
use spatie_laravel_standin::{
    Application, filesystem::LocalDisk, locking::FileLocks, scheduling::LocalScheduler,
};
use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

fn fixture() -> (tempfile::TempDir, BackupManager) {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("source.txt");
    fs::write(&file, "restorable data").unwrap();
    let mut config = Config::default();
    config.backup.source.files.include = vec![file];
    config.backup.source.databases.clear();
    config.backup.temporary_directory = root.path().join("temp");
    let mut storage = Storage::default();
    storage.add(
        "local",
        LocalDisk::new(root.path().join("disk"), None).unwrap(),
    );
    (root, BackupManager::new(config, storage))
}
struct FailOnce(AtomicUsize);
impl Lifecycle for FailOnce {
    fn zip_was_created(&self, _path: &std::path::Path) -> Result<()> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(spatie_backup::Error::Backup("temporary failure".into()));
        }
        Ok(())
    }
}
#[test]
fn registered_commands_retry_and_scheduler_runs_only_once_in_a_due_minute() {
    let (_root, mut manager) = fixture();
    manager.config.backup.tries = 2;
    manager.lifecycle = Arc::new(FailOnce(AtomicUsize::new(0)));
    let mut app = Application::default();
    instance(app.container_mut(), Mutex::new(manager)).unwrap();
    BackupServiceProvider.register(&mut app).unwrap();
    let mut scheduler = LocalScheduler::default();
    scheduler
        .register(ScheduledCommand {
            command: "backup:run".into(),
            arguments: vec![],
            expression: "30 1 * * *".into(),
            timezone: "Europe/Brussels".into(),
        })
        .unwrap();
    let now = Utc.with_ymd_and_hms(2026, 11, 23, 0, 30, 0).unwrap();
    let output = scheduler.run_pending(&app, now).unwrap();
    assert_eq!(output.len(), 1);
    assert_eq!(output[0].exit_code, 0, "{}", output[0].stdout);
    assert!(scheduler.run_pending(&app, now).unwrap().is_empty());
    assert!(
        scheduler
            .run_pending(&app, now + chrono::Duration::minutes(1))
            .unwrap()
            .is_empty()
    );
    let list = app
        .commands()
        .find("backup:list")
        .unwrap()
        .run(&app, &[])
        .unwrap();
    let statuses: serde_json::Value = serde_json::from_str(&list.stdout).unwrap();
    assert_eq!(statuses[0]["backups"].as_array().unwrap().len(), 1);
}
#[test]
fn isolation_contention_returns_requested_code_and_notification_suppression_keeps_events() {
    let (root, mut manager) = fixture();
    let locks = FileLocks {
        directory: root.path().join("locks"),
    };
    let guard = locks.acquire("backup").unwrap().unwrap();
    manager.locks = Some(Arc::new(locks));
    let cli = Cli::parse_from(["backup", "backup:run", "--isolated=42"]);
    assert_eq!(manager.execute(&cli.command, Utc::now()).unwrap().0, 42);
    drop(guard);
    struct CountEvents(Arc<AtomicUsize>);
    impl Lifecycle for CountEvents {
        fn event(&self, name: &str, _payload: serde_json::Value) -> Result<()> {
            if name == "BackupWasSuccessful" {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        }
    }
    let count = Arc::new(AtomicUsize::new(0));
    let mut handler = EventHandler::new(manager.config.notifications.clone());
    handler.hooks = Arc::new(CountEvents(count.clone()));
    manager.lifecycle = Arc::new(handler);
    let cli = Cli::parse_from([
        "backup",
        "backup:run",
        "--isolated",
        "--disable-notifications",
    ]);
    assert_eq!(manager.execute(&cli.command, Utc::now()).unwrap().0, 0);
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
#[test]
fn standalone_config_password_and_named_logging_survive_config_loading() {
    let (root, mut manager) = fixture();
    let config = root.path().join("backup.json");
    let host = root.path().join("host.json");
    let log = root.path().join("backup.log");
    manager.config.log_channel = Some("backup".into());
    manager.config.backup.source.files.relative_path = Some(root.path().to_path_buf());
    fs::write(&config, serde_json::to_vec(&manager.config).unwrap()).unwrap();
    fs::write(
        &host,
        serde_json::to_vec(&serde_json::json!({
            "disks": {"local": {"driver": "local", "root": root.path().join("out")}},
            "log_channels": {"backup": log}
        }))
        .unwrap(),
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_spatie-backup"))
        .args([
            "backup:run",
            "--config",
            config.to_str().unwrap(),
            "--disable-notifications",
            "--filename",
            "encrypted.zip",
        ])
        .env("BACKUP_HOST_CONFIG", host)
        .env("BACKUP_ARCHIVE_PASSWORD", "test secret")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut zip = zip::ZipArchive::new(
        fs::File::open(root.path().join("out/laravel-backup/encrypted.zip")).unwrap(),
    )
    .unwrap();
    assert!(zip.by_name("source.txt").is_err());
    let mut restored = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name_decrypt("source.txt", b"test secret").unwrap(),
        &mut restored,
    )
    .unwrap();
    assert_eq!(restored, "restorable data");
    assert!(
        fs::read_to_string(log)
            .unwrap()
            .contains("Backup command completed")
    );
}
