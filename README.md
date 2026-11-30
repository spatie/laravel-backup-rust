# Application backups

Backup package for `laravel-rust` 0.1.0. It creates ZIP archives of application files and native database dumps, copies them to configured Laravel storage disks, removes old backups and monitors backup health.

Requires Rust 1.99+, a C compiler for SQLite, and the native dump tool for each database being backed up.

## Installation

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
spatie-laravel-backup = { path = "../laravel-backup-rust" }
```

The Rust import is `spatie_backup`. Setup uses `spatie-laravel-package-tools`, pinned to its reviewed Git revision. Database execution uses `spatie-db-dumper`. There are no bundled framework crates. Dependencies are public; CI only configures Git authentication when `SPATIE_GITHUB_TOKEN` is set.

## Integration

Register the provider in your Laravel application. Database connections, filesystems, mail transports and the scheduler belong to Laravel, not a second backup runtime.

```rust,no_run
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{service_provider, Config};

fn main() -> std::process::ExitCode {
    laravel::Application::configure()
        .with_providers(|providers| { providers.add(service_provider()); })
        .with_config(|config, _| {
            config.database.add_connection("sqlite", ConnectionConfig::new("sqlite://database/app.sqlite?mode=rwc"));
            config.filesystems.add_disk("backups", LocalDisk::new("storage/backups"));

            let mut backup = Config::default();
            backup.backup.source.databases = vec!["sqlite".into()];
            backup.backup.source.files.include = vec!["app".into(), "database".into()];
            backup.backup.destination.disks = vec!["backups".into()];
            backup.monitor_backups[0].disks = vec!["backups".into()];
            config.set(backup);
        })
        .with_schedule(|schedule, _| {
            schedule.command("backup:clean --isolated").daily_at("01:00");
            schedule.command("backup:run --isolated").daily_at("01:30");
            schedule.command("backup:monitor").daily_at("03:00");
        })
        .run()
}
```

Run `backup:run`, `backup:clean`, `backup:list` and `backup:monitor` through your application's console. Run Laravel's `schedule:run` every minute to execute scheduled commands. `backup:list` prints JSON; an unhealthy monitor exits unsuccessfully.

The bundled binary also boots a real Laravel application. Its default connection uses `DB_CONNECTION` and `DATABASE_URL`, and its local disk defaults to `storage/app/private`. `BACKUP_CONFIG` loads the package's JSON configuration at startup; `--config path.json` scopes an alternate package configuration to one command. Neither replaces Laravel's database or disk configuration.

```sh
cargo run -- backup:run --disable-notifications
cargo run --example config > backup.json
cargo run -- backup:run --config backup.json --only-files
```

## Storage, events and notifications

- Local disks are tested end to end. Enable the package's `s3` feature for Laravel's S3 disk. Azure and GCS are not provided by the framework and are no longer bundled here.
- Native SQLite dumps are restored into a fresh database in tests. In-memory SQLite cannot be read by an external dump process and fails explicitly. Enable `database-mysql` or `database-postgres` for typed connection settings for those drivers. Live MySQL, MariaDB, PostgreSQL and S3 services are not exercised by this package's tests.
- Subscribe to individual types in `spatie_backup::events` through Laravel's event dispatcher. Mutable `Lifecycle` hooks can change dumpers, manifests and archives before publication.
- Mail, Slack, Discord and generic JSON webhooks use Laravel notifications. Discord and webhook channels register native delivery jobs. Applications can queue notifications with their own connection, queue and delay options. Laravel has log, Resend and optional SES mail transports, but no SMTP transport.
- Notification settings are typed sections under `notifications.mail`, `.slack`, `.discord` and `.webhook`. Custom notification factories replace message content. Application listeners can send to recipients implementing Laravel's native notification traits.
- Override `Mutex<BackupManager>` with `with_services(...).bind(...)` to install custom cleanup strategies, health checks, dumpers or lifecycle hooks for every command. The default binding is transient; changing a separately resolved manager does not change future commands.
- The provider reads `APP_NAME`, `APP_ENV`, `DB_CONNECTION` and `BACKUP_ARCHIVE_PASSWORD`. Source, exclusion, relative archive and temporary paths resolve against `config.app.base_path`, including alternate JSON configurations.
- Backup activity logs use Laravel's logging subscriber with target `spatie_backup`. Set `log_enabled = false` to suppress them. Routing to files or other sinks belongs to Laravel's logging configuration.
- The package retains its 31 notification catalogs because the framework has no localization API. These are package message content, not a replacement translation service.
- `--isolated` uses Laravel cache locks. The default memory store coordinates only one application process; use a shared database/Redis cache for multiple processes or servers. The lease is 24 hours, so keep each command below that duration.

Read [installation and setup](docs/installation-and-setup.md), [notifications](docs/sending-notifications/overview.md) and [testing](TESTING.md).

## Development

Install `sqlite3`, `gzip` and `bzip2`, then run `cargo test --locked --all-features`. Tests boot the real framework and execute real console commands and scheduled backups. They do not skip the native SQLite restore test.

This package has `publish = false` and is not distributed through crates.io. See [LICENSE.md](LICENSE.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
