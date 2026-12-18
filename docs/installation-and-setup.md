---
title: Installation and setup
weight: 5
---

## Basic installation

- Install version 0.1.9 from crates.io. The provider requires `spatie-laravel-package-tools >=0.1.10, <1.0` and Laravel Rust >=0.3.0, <1.0.

```toml
[dependencies]
laravel = { package = "laravel-rust", version = ">=0.3.0, <1.0", default-features = false, features = ["database-sqlite"] }
spatie-laravel-backup = { version = "0.1.9", features = ["database-sqlite"] }
```

- Register `service_provider()` in `Application::configure().with_providers(...)`. It uses package tools to install the `spatie_backup::Config` section, a transient container-managed `tokio::sync::Mutex<BackupManager>` and the four backup commands.
- Edit the registered section with `section_mut::<Config>()` in `with_config` to preserve environment-backed defaults. Package tools is installed from crates.io.

```rust
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{service_provider, Config};

let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::default())
#   .with_env("BACKUP_ARCHIVE_PASSWORD", "doctest-only-password")
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.database.default = "sqlite".into();
        config.database.add_connection("sqlite", ConnectionConfig::new("sqlite://database/app.sqlite?mode=rwc"));
        config.filesystems.add_disk("backups", LocalDisk::new("storage/backups"));
        let backup = config.section_mut::<Config>();
        backup.backup.source.files.include = vec!["app".into(), "database".into()];
        backup.backup.destination.disks = vec!["backups".into()];
        backup.monitor_backups[0].disks = vec!["backups".into()];
    })
    .create();
# assert_eq!(app.config().section::<Config>().backup.password.as_deref(), Some("doctest-only-password"));
# drop(app);
```

- Use `.run()` instead of `.create()` in your application's `main` to start its console/HTTP entry point. Constructing the application does not create or dump a database.

## Configuring backup settings

- `Config::default()` contains the complete package defaults. Generate an environment-backed JSON copy with `cargo run --features database-sqlite --example config > backup.json`, selecting the backend used by your application.
- The file contains backup policy and connection/disk names, not database credentials or disk definitions. It includes `BACKUP_ARCHIVE_PASSWORD` when set; keep the generated file out of version control.
- Unknown keys fail. Set source paths, destination disks, monitored disks, retention and notification recipients before using it.

- `--config path.json` loads an alternate package config for one command. It does not mutate Laravel's config repository or replace its connection/storage definitions.
- For the bundled binary, `BACKUP_CONFIG` optionally loads this package section at startup.
- Source includes, exclusions, relative archive paths and temporary directories resolve against `config.app.base_path`. CLI `--exclude` paths use that same root.

- The provider reads `APP_NAME` for the backup and monitored-backup name, and `BACKUP_ARCHIVE_PASSWORD` for archive encryption. The manager resolves unspecified database sources and notification labels from the final application configuration, after `with_config` has run. The typed section keeps these settings as `None` until resolution.
- Laravel's mail config supplies the sender unless `notifications.mail.from` overrides it.
- `log_enabled = false` disables backup activity messages. Otherwise they use the `spatie_backup` tracing target and Laravel's configured logging sinks; no separate logger is installed.

- Laravel's standalone defaults read `DB_CONNECTION`, `DATABASE_URL` and its normal filesystem/mail/cache environment variables. Use application config for additional disks/connections.
- The default local disk is `storage/app/private`, so a backup named `laravel-backup` lands in `storage/app/private/laravel-backup`.
- SQLite paths resolve against `config.app.base_path`; in-memory SQLite cannot be dumped by a separate process.

## Upgrading from 0.1.0

Version 0.1.1 changes configuration field types and database feature defaults. Apply these changes when upgrading:

- Database drivers are opt-in. Enable `database-sqlite` for SQLite, `database-mysql` for typed MySQL/MariaDB options, or `database-postgres` for typed PostgreSQL options. PostgreSQL and MySQL connection URLs do not need typed-driver features. Enabling a driver on Laravel alone does not enable this package's typed adapter.
- `backup.source.databases` is now `Option<Vec<String>>`. Leave it `None` to inherit the final default database, set `Some(vec!["reporting".into()])` to choose sources, or `Some(vec![])` to disable database dumps. In JSON, omit the key or use `null` to inherit; arrays, including `[]`, are explicit overrides.
- `notifications.application_name` is now `Option<String>`. Leave it `None` to inherit the final application name/environment or set `Some("My application (production)".into())` to override it. JSON strings remain explicit overrides, even if they equal an earlier default or are empty.
- Alternate `--config` files and `BACKUP_CONFIG` use the same inheritance rules. Existing JSON arrays and notification strings retain their meaning.
- Console archive dates, retention and health checks now use Laravel's clock. `BackupManager::execute` and `BackupJob::run` still accept explicit Chrono timestamps for direct callers.

## Scheduling

- Register commands with Laravel's scheduler:

```rust
let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(spatie_backup::service_provider()); })
    .with_schedule(|schedule, _| {
        schedule.command("backup:clean --isolated").daily_at("01:00");
        schedule.command("backup:run --isolated").daily_at("01:30");
        schedule.command("backup:monitor").daily_at("03:00");
    })
    .create();
# drop(app);
```

- Run the application's `schedule:run` command every minute under your process supervisor or cron. Missed runs and host supervision are not managed by this package.
- Use a shared Laravel cache store for `--isolated` across processes. Its default memory cache is not a distributed lock.

## Dumping the database

- The manager imports configured Laravel connection URLs and typed driver options. It selects the first read endpoint when present, otherwise the writer.
- Native tools do not share a SQLx transaction, initialization SQL or sticky-session state. SQLite files, including typed SQLite filenames, resolve against the application's base directory.

- Configure native tool options in `Lifecycle::dumping_database`. Keep the normal `EventHandler` when adding hooks:

```rust
use spatie_backup::{Lifecycle, Result, notifications::EventHandler};

struct DumpOptions;
#[async_trait::async_trait]
impl Lifecycle for DumpOptions {
    fn dumping_database(&self, _: &str, dumper: &mut spatie_db_dumper::DbDumper) -> Result<()> {
        *dumper = dumper.clone().exclude_tables(["sessions", "cache"]);
        Ok(())
    }
}
let mut events = EventHandler::new(Default::default());
events.hooks = std::sync::Arc::new(DumpOptions);
// Assign Arc::new(events) to your resolved BackupManager's lifecycle.
```

- To apply these hooks to console commands, replace the transient binding in `with_services`. Resolving and mutating a separate manager does not affect a later command:

```rust
use spatie_backup::{commands::BackupManager, notifications::EventHandler};
use tokio::sync::Mutex;
# let app = laravel::Application::configure().replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(spatie_backup::service_provider()); })
    .with_services(|services| {
        services.bind(async |_| {
            let mut manager = BackupManager::from_framework()?;
            let events = EventHandler::new(manager.config.notifications.clone());
            // Set events.hooks and events.notifications here.
            manager.lifecycle = std::sync::Arc::new(events);
            // Set manager.cleanup_strategy, checks or dumpers here.
            Ok(Mutex::new(manager))
        });
    })
# .create();
# drop(app);
```

- Native dump execution runs on Tokio's blocking pool. Configure the dumper's timeout and tool-specific options in the hook. Extra options are literal arguments, never shell commands.
- Commands wait for backup and cleanup to finish. Application-owned Laravel jobs can invoke the public manager and select their own queue options.

## Monitoring and notifications

- Use a separate monitoring host when possible, so a broken application cannot hide its missing backups. See [monitoring](monitoring-the-health-of-all-backups/overview.md) and [notifications](sending-notifications/overview.md).
