---
title: Installation and setup
weight: 5
---

## Basic installation

You can install this package via Git:

```toml
[dependencies]
spatie-backup = { git = "https://github.com/spatie/laravel-backup-rust.git", branch = "main" }
```

Access to the private repository is required. Commit your application's `Cargo.lock` to keep its dependency revisions pinned.

Register `BackupServiceProvider` with your host. The standalone command does not need a service provider.

To write the config file to `config/backup.json` run:

```bash
mkdir -p config
cargo run --example config > config/backup.json
```

The package includes 31 translation catalogs. Set `notifications.locale` in the configuration to select one. Custom notification factories can replace individual notifications.

This is the default contents of the configuration:

```rust
# use spatie_backup::{Config, config::*, notifications::NotificationsConfig};
# use std::collections::BTreeMap;

let config = Config {
    backup: BackupConfig {
        // The name of this application. You can use this name to monitor the backups.
        name: std::env::var("APP_NAME").unwrap_or_else(|_| "laravel-backup".into()),
        source: SourceConfig {
            files: SourceFilesConfig {
                // The list of directories and files that will be included in the backup.
                include: vec![
                    std::env::current_dir()?,
                    // "storage".into(), // Include if you use zero downtime deployments and don't follow symlinks
                ],
                // These directories and files will be excluded from the backup.
                //
                // Directories used by the backup process will automatically be excluded.
                exclude: vec!["vendor".into(), "node_modules".into(), "storage/framework".into()],
                // Determines if symlinks should be followed.
                follow_links: false,
                // Determines if it should avoid unreadable folders.
                ignore_unreadable_directories: false,
                // This path is used to make directories in resulting zip-file relative.
                // Set to None to include the complete absolute path.
                relative_path: None,
            },
            // The names of the connections to the databases that should be backed up.
            // MySQL, PostgreSQL, SQLite and Mongo databases are supported.
            databases: vec![std::env::var("DB_CONNECTION").unwrap_or_else(|_| "mysql".into())],
        },
        // The database dump can be compressed to decrease disk space usage.
        // If you do not want any compressor at all, set it to None.
        database_dump_compressor: None,
        // If specified, the database dumped file name will contain a timestamp.
        database_dump_file_timestamp_format: None,
        // The base of the dump filename, either database or connection.
        database_dump_filename_base: DumpFilenameBase::Database,
        // If not specified, the file extension will be .archive for MongoDB and .sql for all other databases.
        // The file extension should be specified without a leading dot.
        database_dump_file_extension: String::new(),
        destination: DestinationConfig {
            // The compression algorithm to be used for creating the zip archive.
            compression_method: Compression::Deflate,
            // The compression level corresponding to the used algorithm; an integer between 0 and 9.
            compression_level: 9,
            // The filename prefix used for the backup zip file.
            filename_prefix: String::new(),
            // The disk names on which the backups will be stored.
            disks: vec!["local".into()],
            // Determines whether to allow backups to continue when some targets fail instead of failing completely.
            continue_on_failure: false,
        },
        // The directory where the temporary files will be stored.
        temporary_directory: "storage/app/backup-temp".into(),
        // The password to be used for archive encryption.
        // Set to None or leave it empty to disable encryption.
        password: std::env::var("BACKUP_ARCHIVE_PASSWORD").ok(),
        // The encryption algorithm to be used for archive encryption.
        encryption: Encryption::Default,
        // After creating the zip, verify it can be opened and contains files.
        // Recommended for critical backups but adds a small overhead.
        verify_backup: false,
        // The number of attempts, in case the backup command encounters an error.
        tries: 1,
        // The number of seconds to wait before attempting a new backup if the previous try failed.
        retry_delay: 0,
#         timezone: "UTC".into(),
    },
    // You can get notified when specific events occur. Out of the box you can use mail and Slack.
    notifications: NotificationsConfig {
        notifications: BTreeMap::from([
            ("BackupHasFailed".into(), vec!["mail".into()]),
            ("UnhealthyBackupWasFound".into(), vec!["mail".into()]),
            ("CleanupHasFailed".into(), vec!["mail".into()]),
            ("BackupWasSuccessful".into(), vec!["mail".into()]),
            ("HealthyBackupWasFound".into(), vec!["mail".into()]),
            ("CleanupWasSuccessful".into(), vec!["mail".into()]),
        ]),
        routes: BTreeMap::from([
            ("mail".into(), serde_json::json!({
                "to": "your@example.com",
                "from": format!("{} <{}>",
                    std::env::var("MAIL_FROM_NAME").unwrap_or_else(|_| "Example".into()),
                    std::env::var("MAIL_FROM_ADDRESS").unwrap_or_else(|_| "hello@example.com".into())),
            })),
            ("slack".into(), serde_json::json!({
                "url": "",
                // If this is set to null the default channel of the webhook will be used.
                "channel": null,
                "username": null,
                "icon_emoji": null,
            })),
            ("discord".into(), serde_json::json!({
                "url": "",
                // If this is an empty string, the name field on the webhook will be used.
                "username": "",
                // If this is an empty string, the avatar on the webhook will be used.
                "avatar_url": "",
            })),
            // A generic webhook channel that POSTs JSON to a URL.
            // Useful for Mattermost, Microsoft Teams, or custom integrations.
            ("webhook".into(), serde_json::json!({"url": ""})),
        ]),
#         locale: "en".into(),
#         application_name: "Laravel (production)".into(),
    },
    // Here you can specify which backups should be monitored.
    // If a backup does not meet the specified requirements the UnhealthyBackupWasFound event will be fired.
    monitor_backups: vec![
        MonitoredBackupConfig {
            name: std::env::var("APP_NAME").unwrap_or_else(|_| "laravel-backup".into()),
            disks: vec!["local".into()],
            health_checks: BTreeMap::from([
                ("MaximumAgeInDays".into(), 1.0),
                ("MaximumStorageInMegabytes".into(), 5000.0),
            ]),
        },
        /*
        MonitoredBackupConfig {
            name: "name of the second app".into(),
            disks: vec!["local".into(), "s3".into()],
            health_checks: BTreeMap::from([
                ("MaximumAgeInDays".into(), 1.0),
                ("MaximumStorageInMegabytes".into(), 5000.0),
            ]),
        },
        */
    ],
    cleanup: CleanupConfig {
        default_strategy: StrategyConfig {
            keep_all_backups_for_days: 7,
            keep_daily_backups_for_days: 16,
            keep_weekly_backups_for_weeks: 8,
            keep_monthly_backups_for_months: 4,
            keep_yearly_backups_for_years: 2,
            // Set None for unlimited size.
            delete_oldest_backups_when_using_more_megabytes_than: Some(5000),
        },
        tries: 1,
        retry_delay: 0,
    },
#     log_channel: None,
};
# config.validate()?;
# assert_eq!(config.notifications.routes["slack"]["url"], "");
# assert_eq!(config.cleanup.default_strategy.keep_weekly_backups_for_weeks, 8);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The unused routes can be left empty until you enable their channels. Custom notifiables and cleanup strategies are registered on the host, not named in JSON. See [PARITY.md](https://github.com/spatie/laravel-backup-rust/blob/main/PARITY.md) for the typed and host-owned replacements.

## Configuring the backup disk

By default, the backup will be saved into the `storage/app/laravel-backup/` directory of your application.
We recommend that you create a disk named `backups` (you can use any name you prefer) in your host and specify that name in `backup.destination.disks`.

The standalone command reads host services from the file named by `BACKUP_HOST_CONFIG`. For example:

```json
{
  "disks": { "backups": { "driver": "local", "root": "storage/backups" } },
  "connections": {
    "mysql": { "driver": "mysql", "database": "database", "username": "user", "password": "" }
  }
}
```

Cloud disks use `s3` with a `bucket`, `azure` with a `container`, or `gcs` with a `bucket`. Their credentials come from the provider's standard environment variables. For S3-compatible services, configure the provider's endpoint and region environment variables as well. Keep credential files outside the paths being backed up unless you intend to include them.

To use a dedicated log channel, set `log_channel` to its name and add `"log_channels": {"backups": "storage/logs/backups.log"}` to the host configuration. Create the log directory first. Embedded hosts register the corresponding framework `Reporter` on `manager.reporters`.

## Scheduling

After you have performed the basic installation you can start using the `backup:run`, `backup:clean`, `backup:list` and `backup:monitor` commands. In most cases you'll want to schedule these commands so you don't have to manually run `backup:run` everytime you need a new backup.

The commands can be scheduled with the host's scheduler, just like any other command.

```rust
use spatie_laravel_contracts::scheduling::{ScheduledCommand, Scheduler};
# use spatie_laravel_standin::scheduling::LocalScheduler;
# let mut schedule = LocalScheduler::default();
schedule.register(ScheduledCommand {
    command: "backup:clean".into(), arguments: vec![],
    expression: "0 1 * * *".into(), timezone: "UTC".into(),
})?;
schedule.register(ScheduledCommand {
    command: "backup:run".into(), arguments: vec![],
    expression: "30 1 * * *".into(), timezone: "UTC".into(),
})?;
# assert_eq!(schedule.tasks().iter().map(|task| (task.command.as_str(), task.expression.as_str())).collect::<Vec<_>>(), [("backup:clean", "0 1 * * *"), ("backup:run", "30 1 * * *")]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Call `schedule.run_pending(&runtime, now)` at least once per minute. The host owns process supervision. It does not replay missed minutes.

Of course, the times used in the code above are just examples. Adjust them to suit your own preferences. It is generally a good idea to avoid the timeslot between 02:00 and 03:00 at night in areas where daylight saving time changes occur, as this causes sometimes a double backup or (worse) no backup at all.

If a backup cannot be taken successfully, the `backup:run` command returns an exit code of 1 which signals a general error, so you can use the command result to specify code to be executed if the scheduled backup succeeds or fails. The included scheduler returns command results rather than providing task hooks:

```rust
# use spatie_backup::{Config, Storage, BackupServiceProvider, commands::BackupManager};
# use spatie_laravel_contracts::{Runtime, ServiceProvider, instance, scheduling::{ScheduledCommand, Scheduler}};
# use spatie_laravel_standin::{Application, filesystem::LocalDisk, scheduling::LocalScheduler};
# use std::sync::Mutex;
# for fail in [false, true] {
# let root = tempfile::tempdir()?;
# let source = root.path().join("source.txt");
# if !fail { std::fs::write(&source, b"backup contents")?; }
# let mut config = Config::default();
# config.backup.source.files.include = vec![source];
# config.backup.source.databases.clear();
# config.backup.temporary_directory = root.path().join("temp");
# let mut storage = Storage::default();
# storage.add("local", LocalDisk::new(root.path().join("backups"), None)?);
# let mut runtime = Application::default();
# instance(runtime.container_mut(), Mutex::new(BackupManager::new(config, storage)))?;
# BackupServiceProvider.register(&mut runtime)?;
# let mut schedule = LocalScheduler::default();
# let now = "2026-11-23T01:00:00Z".parse()?;
schedule.register(ScheduledCommand {
    command: "backup:run".into(), arguments: vec![],
    expression: "0 1 * * *".into(), timezone: "UTC".into(),
})?;
for output in schedule.run_pending(&runtime, now)? {
    if output.exit_code != 0 {
        // ...
#         assert!(fail);
    } else {
        // ...
#         assert!(!fail);
    }
}
# assert_eq!(std::fs::read_dir(root.path().join("backups/laravel-backup")).map(|entries| entries.count()).unwrap_or(0), usize::from(!fail));
# }
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Monitoring

If your application is broken, the scheduled jobs cannot run anymore. You might also simply forget to add a cron job needed to trigger scheduling. In either case, you may think backups are being made when in fact nothing is being backed up.

To find out about problems with your backups, the package ships with monitoring functionality. It will inform you when backups become too old or when they take up too much storage.

Learn how to [set up monitoring](monitoring-the-health-of-all-backups/overview.md).

## Dumping the database

`mysqldump` is used to backup MySQL databases. `pg_dump` is used to dump PostgreSQL databases. If these binaries are not installed in a default location, you can add a key named `dump.dump_binary_path` to the connection in the host configuration. **Only fill in the path to the binary**. Do not include the name of the binary itself.

You can set a limit by providing a `dump.timeout` config key which specifies, in seconds, how long the command may run. Unlike the PHP package, the external dumper has no deadline by default. Zero disables the dumper deadline.

Here's an example for MySQL:

```rust
# use spatie_backup::database::DbDumperFactory;
# let mut factory = DbDumperFactory::default();
factory.connections.insert("mysql".into(), serde_json::json!({
    "driver": "mysql",
    "dump": {
        "dump_binary_path": "/path/to/the/binary", // only the path, so without mysqldump or pg_dump
        "use_single_transaction": true,
        "timeout": 60 * 5, // 5 minute timeout
        "exclude_tables": ["table1", "table2"],
        "add_extra_option": "--optionname=optionvalue" // for example --column-statistics=0
    }
}));
# factory.connections.get_mut("mysql").unwrap()["database"] = "database".into();
# factory.connections.get_mut("mysql").unwrap()["username"] = "user".into();
# let command = factory.create_from_connection("mysql")?.get_dump_command()?;
# assert!(command.args().iter().any(|arg| arg == "--single-transaction"));
# assert!(command.args().iter().any(|arg| arg == "--ignore-table=database.table1"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Extra options are literal arguments, not shell commands. For an option and a separate value, use an array of two strings. Assign the factory to `manager.dumpers`.

## SkipSsl in MySQL/MariaDB database connection

Set the value of `dump.skip_ssl` to `true` in your host configuration to bypass **`TLS/SSL error: self-signed certificate`** error while establishing a database connection.

Here's an example for MySQL:

```rust
# use spatie_backup::database::DbDumperFactory;
# let mut factory = DbDumperFactory::default();
factory.connections.insert("mysql".into(), serde_json::json!({
    "driver": "mysql",
    "dump": {
        "dump_binary_path": "/path/to/the/binary", // only the path, so without mysqldump or pg_dump
        "skip_ssl": true // default value is false
    }
}));
# factory.connections.get_mut("mysql").unwrap()["database"] = "database".into();
# factory.connections.get_mut("mysql").unwrap()["username"] = "user".into();
# let command = factory.create_from_connection("mysql")?.get_dump_command()?;
# let credentials = command.args().iter().find_map(|arg| arg.to_str()?.strip_prefix("--defaults-extra-file=")).unwrap();
# assert!(std::fs::read_to_string(credentials)?.lines().any(|line| line == "ssl-mode=DISABLED"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Timestamp form of database dumps

By default, database dump filenames do not contain a timestamp. If you would like to add a timestamp, you can set the timestamp format to be used in the config.

For example, to save a database dump with a timestamp in the format of Y-m-d-H-i-s:

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
config.backup.database_dump_file_timestamp_format = Some("%Y-%m-%d-%H-%M-%S".into());
# assert_eq!(config.backup.database_dump_file_timestamp_format.as_deref(), Some("%Y-%m-%d-%H-%M-%S"));
```

> This relates to the names of the database dump files **within** the overall backup `zip` file that is generated. Rust uses strftime tokens rather than PHP date tokens.

### Base name of database dumps

By default, database dump filenames use the database name. If you would like to name dump files with the connection name, you can set that in the config.

For example, to save a database dump using the connection name in the filename:

```rust
# use spatie_backup::{Config, config::DumpFilenameBase};
# let mut config = Config::default();
config.backup.database_dump_filename_base = DumpFilenameBase::Connection;
# assert!(matches!(config.backup.database_dump_filename_base, DumpFilenameBase::Connection));
```

> This relates to the names of the database dump files **within** the overall backup `zip` file that is generated.

### File extensions of database dumps

By default, database dump files are named `.sql`, except for the MongoDB driver which are named `.archive`. If you would like to override this, you can set the file extension to be used in the config.

For example, to save a database dump as a `.txt` file:

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
config.backup.database_dump_file_extension = "txt".into();
# assert_eq!(config.backup.database_dump_file_extension, "txt");
```

> This relates to the names of the database dump files **within** the overall backup `zip` file that is generated.

### Custom database dumpers

If you need to have a custom database dumper for a driver, you can use `DbDumperFactory::extend()`. It expects the first argument to be the driver name and the second to be a callback that returns an instance of `DbDumper`.

```rust
# use spatie_backup::database::DbDumperFactory;
# use spatie_db_dumper::{Database, DbDumper};
# use std::sync::Arc;
# struct YourCustomMysqlDumper;
# impl YourCustomMysqlDumper { fn create() -> DbDumper { DbDumper::new(Database::MySql) } }
# let mut factory = DbDumperFactory::default();
factory.extend("mysql", Arc::new(|_| {
    Ok(YourCustomMysqlDumper::create())
}));
# factory.connections.insert("mysql".into(), serde_json::json!({"driver": "mysql", "database": "database"}));
# assert_eq!(factory.create_from_connection("mysql")?.database(), Database::MySql);
# Ok::<(), Box<dyn std::error::Error>>(())
```

```rust
use spatie_db_dumper::{Database, DbDumper};

struct YourCustomMysqlDumper;

impl YourCustomMysqlDumper {
    fn create() -> DbDumper {
        DbDumper::new(Database::MySql)
    }
}
# assert_eq!(YourCustomMysqlDumper::create().database(), Database::MySql);
```

Rust uses a factory callback rather than PHP inheritance. The callback can configure a native driver or select a different native binary; it returns the external db-dumper crate's builder.
