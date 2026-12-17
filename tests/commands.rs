//! Real console commands, scheduling, retries and isolation.

use clap::Parser;
use laravel::{
    config::{database::ConnectionConfig, filesystems::LocalDisk},
    testing::MakesConsoleRequests,
    time::ToSpan,
};
use spatie_backup::{
    Config, Lifecycle, Result,
    commands::{BackupManager, Cli},
    service_provider,
};
use std::{
    fs,
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

fn application(root: &std::path::Path) -> laravel::Application {
    let root = root.to_owned();
    laravel::Application::configure()
        .for_testing(&root)
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(move |config, _| {
            config.app.base_path = root.clone();
            config.filesystems.disks.clear();
            config
                .filesystems
                .add_disk("local", LocalDisk::new(root.join("disk")));
            config.database.default = "sqlite".into();
            config.database.add_connection(
                "sqlite",
                ConnectionConfig::new(format!(
                    "sqlite://{}?mode=rwc",
                    root.join("app.sqlite").display()
                )),
            );
            let mut backup = Config::default();
            backup.backup.source.files.include = vec![root.join("source.txt")];
            backup.backup.source.files.relative_path = Some(root.clone());
            backup.backup.temporary_directory = root.join("temp");
            backup.backup.verify_backup = true;
            config.set(backup);
        })
        .with_schedule(|schedule, _| {
            schedule
                .command("backup:run --disable-notifications --filename scheduled.zip")
                .every_minute();
        })
        .create()
}

#[tokio::test]
async fn real_commands_dump_the_framework_database_and_restore_files_then_monitor_and_clean() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("source.txt"), "restorable data").unwrap();
    let app = application(root.path());
    app.scope(async || {
        laravel::db::query!("CREATE TABLE invoices(id INTEGER PRIMARY KEY, amount INTEGER)")
            .statement()
            .await
            .unwrap();
        laravel::db::query!("INSERT INTO invoices VALUES (7, 1234)")
            .insert()
            .await
            .unwrap();
    })
    .await;
    app.command("backup:run --disable-notifications --isolated --filename cancelled.zip")
        .sends_signal(laravel::console::Signal::Interrupt)
        .await
        .assert_failed();
    assert!(
        !root
            .path()
            .join("disk/laravel-backup/cancelled.zip")
            .exists()
    );
    let temporary = root.path().join("temp");
    assert!(
        !temporary.exists() || fs::read_dir(temporary).unwrap().next().is_none(),
        "a cancelled backup must not leave temporary files, even if cancelled before setup"
    );
    app.scope(async || {
        let events = laravel::event::fake();
        let mail = laravel::mail::fake();
        app.command("backup:run --filename manual.zip")
            .await
            .assert_successful();
        events.assert_dispatched_where::<spatie_backup::notifications::Event>(|event| {
            event.name == "BackupWasSuccessful" && event.payload["disk_name"] == "local"
        });
        events.assert_dispatched_where::<spatie_backup::events::BackupWasSuccessful>(|event| {
            event.disk_name == "local" && event.backup_name == "laravel-backup"
        });
        events.assert_dispatched::<spatie_backup::events::DumpingDatabase>();
        events.assert_dispatched::<spatie_backup::events::BackupManifestWasCreated>();
        events.assert_dispatched::<spatie_backup::events::BackupZipWasCreated>();
        mail.assert_sent_times::<laravel::mail::Message>(1);
    })
    .await;
    let mut archive = zip::ZipArchive::new(
        fs::File::open(root.path().join("disk/laravel-backup/manual.zip")).unwrap(),
    )
    .unwrap();
    let mut restored = String::new();
    archive
        .by_name("source.txt")
        .unwrap()
        .read_to_string(&mut restored)
        .unwrap();
    assert_eq!(restored, "restorable data");
    let mut dump = String::new();
    archive
        .by_name("db-dumps/sqlite-sqlite-database.sql")
        .unwrap()
        .read_to_string(&mut dump)
        .unwrap();
    let restored_url = format!(
        "sqlite://{}?mode=rwc",
        root.path().join("restored.sqlite").display()
    );
    app.scope(async || {
        let manager = laravel::db::manager();
        manager.add_connection("restored", ConnectionConfig::new(restored_url));
        let connection = manager.connection("restored").unwrap();
        // This is the SQL just extracted from our own temporary backup, not user input.
        connection
            .query(laravel::db::AssertSqlSafe(dump.as_str()))
            .unprepared()
            .await
            .unwrap();
        let rows = connection
            .query("SELECT id, amount FROM invoices")
            .select()
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].try_get::<i64>("id").unwrap(), 7);
        assert_eq!(rows[0].try_get::<i64>("amount").unwrap(), 1234);
        connection.close().await;
    })
    .await;
    drop(archive);
    app.command("backup:list")
        .await
        .assert_successful()
        .assert_output_contains("manual.zip");
    app.command("backup:monitor --disable-notifications")
        .await
        .assert_successful();
    fs::write(
        root.path()
            .join("disk/laravel-backup/2000-01-01-00-00-00.zip"),
        "old",
    )
    .unwrap();
    app.command("backup:clean --disable-notifications")
        .await
        .assert_successful();
    assert!(
        !root
            .path()
            .join("disk/laravel-backup/2000-01-01-00-00-00.zip")
            .exists()
    );
    app.command("schedule:run").await.assert_successful();
    assert!(
        root.path()
            .join("disk/laravel-backup/scheduled.zip")
            .exists()
    );
    app.command("backup:run --not-an-option")
        .await
        .assert_exit_code(2);
    app.command("backup:run --only-to-disk missing --disable-notifications")
        .await
        .assert_failed();
}

struct FailOnce(AtomicUsize);
#[async_trait::async_trait]
impl Lifecycle for FailOnce {
    fn zip_was_created(&self, _: &std::path::Path) -> Result<()> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(spatie_backup::Error::Backup("temporary failure".into()));
        }
        Ok(())
    }
}

#[tokio::test]
async fn framework_cache_locks_contend_release_after_failure_and_allow_retry() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("source.txt"), "data").unwrap();
    let app = application(root.path());
    app.scope(async || {
        let lock = laravel::cache::lock("spatie-backup", 24.hours()).unwrap();
        assert!(lock.acquire().await.unwrap());
        app.command("backup:run --isolated=42")
            .await
            .assert_exit_code(42);
        lock.release().await.unwrap();
        let mut manager = BackupManager::from_framework().unwrap();
        manager.config.backup.source.databases = Some(vec![]);
        manager.config.backup.tries = 2;
        manager.lifecycle = Arc::new(FailOnce(AtomicUsize::new(0)));
        let cli = Cli::parse_from([
            "backup",
            "backup:run",
            "--isolated",
            "--disable-notifications",
        ]);
        assert_eq!(
            manager
                .execute(&cli.command, chrono::Utc::now())
                .await
                .unwrap()
                .0,
            0
        );
        assert!(!lock.is_locked().await.unwrap());
        manager.config.backup.source.files.include.clear();
        assert!(
            manager
                .execute(&cli.command, chrono::Utc::now())
                .await
                .is_err()
        );
        assert!(!lock.is_locked().await.unwrap());
    })
    .await;
}

#[test]
fn standalone_binary_runs_the_real_console_with_an_alternate_config_on_a_small_stack() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("source.txt"), "data").unwrap();
    let mut config = Config::default();
    config.backup.source.files.include = vec![root.path().join("source.txt")];
    config.backup.source.files.relative_path = Some(root.path().to_owned());
    config.backup.source.databases = Some(vec![]);
    config.backup.temporary_directory = root.path().join("temp");
    config.backup.password = Some("secret".into());
    let path = root.path().join("backup.json");
    fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
    let binary = env!("CARGO_BIN_EXE_spatie-laravel-backup");
    // Exercise Windows' default main-stack limit on Unix too.
    let mut command = if cfg!(unix) {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "ulimit -s 1024 && exec \"$@\"", "backup", binary]);
        command
    } else {
        std::process::Command::new(binary)
    };
    let output = command
        .current_dir(root.path())
        .args([
            "backup:run",
            "--config",
            path.to_str().unwrap(),
            "--disable-notifications",
            "--filename",
            "encrypted.zip",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut zip = zip::ZipArchive::new(
        fs::File::open(
            root.path()
                .join("storage/app/private/laravel-backup/encrypted.zip"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(zip.by_name("source.txt").is_err());
    let mut text = String::new();
    zip.by_name_decrypt("source.txt", b"secret")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "data");
}
