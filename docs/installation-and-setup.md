---
title: Installation and setup
weight: 5
---

## Basic installation

Use a path dependency on this package, or its Git URL. The package is not distributed through crates.io.

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
spatie-laravel-backup = { path = "../laravel-backup-rust" }
```

Register `service_provider()` in `Application::configure().with_providers(...)`. It uses package tools to install the `spatie_backup::Config` section, a transient container-managed `tokio::sync::Mutex<BackupManager>` and the four backup commands. Override defaults in `with_config`. Package tools is a pinned public Git dependency; CI authentication is optional.

```rust
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{service_provider, Config};

let app = laravel::Application::configure()
    .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.database.default = "sqlite".into();
        config.database.add_connection("sqlite", ConnectionConfig::new("sqlite://database/app.sqlite?mode=rwc"));
        config.filesystems.add_disk("backups", LocalDisk::new("storage/backups"));
        let mut backup = Config::default();
        backup.backup.source.databases = vec!["sqlite".into()];
        backup.backup.source.files.include = vec!["app".into(), "database".into()];
        backup.backup.destination.disks = vec!["backups".into()];
        backup.monitor_backups[0].disks = vec!["backups".into()];
        config.set(backup);
    })
    .create();
# drop(app);
```

Use `.run()` instead of `.create()` in your application's `main` to start its console/HTTP entry point. The test example does not create or dump a database just by constructing the application.

## Configuring backup settings

`Config::default()` contains the complete package defaults. Generate an environment-backed JSON copy with `cargo run --example config > backup.json`. The file contains backup policy and connection/disk *names*, not another application's database credentials or disk definitions. It includes `BACKUP_ARCHIVE_PASSWORD` when set; keep the generated file out of version control. Unknown keys fail. Set source paths, destination disks, monitored disks, retention and notification recipients before using it.

`--config path.json` loads an alternate package config for one command. It does not mutate Laravel's config repository or replace its connection/storage definitions. For the bundled binary, `BACKUP_CONFIG` optionally loads this package section at startup. Source includes, exclusions, relative archive paths and temporary directories resolve against `config.app.base_path`. CLI `--exclude` paths use that same root.

The provider reads `APP_NAME` for the backup and monitored-backup name, the application's name/environment for notification text, its default database connection, and `BACKUP_ARCHIVE_PASSWORD`. Laravel's mail config supplies the sender unless `notifications.mail.from` overrides it. `log_enabled = false` disables backup activity messages. Otherwise they use the `spatie_backup` tracing target and Laravel's configured logging sinks; no separate logger is installed.

Laravel's standalone defaults read `DB_CONNECTION`, `DATABASE_URL` and its normal filesystem/mail/cache environment variables. The default local disk is `storage/app/private`, so a backup named `laravel-backup` lands in `storage/app/private/laravel-backup`. Use the real application config for additional disks/connections. SQLite paths resolve against `config.app.base_path`; in-memory SQLite cannot be dumped by a separate process.

## Scheduling

Register commands with Laravel's real scheduler:

```rust
let app = laravel::Application::configure()
    .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(spatie_backup::service_provider()); })
    .with_schedule(|schedule, _| {
        schedule.command("backup:clean --isolated").daily_at("01:00");
        schedule.command("backup:run --isolated").daily_at("01:30");
        schedule.command("backup:monitor").daily_at("03:00");
    })
    .create();
# drop(app);
```

Run the application's `schedule:run` command every minute under your process supervisor or cron. Missed runs and host supervision are not managed by this package. Use a shared Laravel cache store for `--isolated` across processes. Its default memory cache is not a distributed lock.

## Dumping the database

The manager imports configured Laravel connection URLs and typed driver options. It selects the first read endpoint when present, otherwise the writer. Native tools do not share a SQLx transaction, initialization SQL or sticky-session state. SQLite files, including typed SQLite filenames, resolve against the application's base directory.

Native tool options belong in `Lifecycle::dumping_database`, not in an invented Laravel database-config field. Keep the normal `EventHandler` when adding hooks:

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

To apply these hooks to console commands, replace the native transient binding in `with_services`. Resolving and mutating a separate manager does not affect a later command:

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

Native dump execution runs on Tokio's blocking pool. Configure the dumper's timeout and tool-specific options in the hook. Extra options are literal arguments, never shell commands. This package has no Eloquent models or configurable queued backup-job type. Backup and cleanup tasks run synchronously inside their async command; application-owned Laravel jobs can invoke the public manager and select their own queue options.

## Monitoring and notifications

Use a separate monitoring host when possible, so a broken application cannot hide its missing backups. See [monitoring](monitoring-the-health-of-all-backups/overview.md) and [notifications](sending-notifications/overview.md). The package retains 31 message catalogs because the framework has no localization API.
