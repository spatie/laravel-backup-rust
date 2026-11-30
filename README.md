# Application backups

Private, unpublished backup package for `laravel-rust` 0.1.0. It creates ZIP archives of application files and native database dumps, copies them to configured Laravel storage disks, removes old backups and monitors backup health.

Requires Rust 1.99+, a C compiler for SQLite, and the native dump tool for each database being backed up. Keep this repository and its integration documentation private.

## Installation

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
spatie-backup = { path = "../laravel-backup-rust" }
```

The package uses the published `spatie-db-dumper` crate. There are no bundled framework crates or private Git dependencies.

## Integration

Register the provider in your Laravel application. Database connections, filesystems, mail transports and the scheduler belong to Laravel, not a second backup runtime.

```rust,no_run
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{BackupServiceProvider, Config};

fn main() -> std::process::ExitCode {
    laravel::Application::configure()
        .with_providers(|providers| { providers.add(BackupServiceProvider); })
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

## Framework support and limits

- Local disks are tested end to end. Enable the package's `s3` feature for Laravel's S3 disk. Azure and GCS are not provided by the framework and are no longer bundled here.
- Native SQLite dumps are restored into a fresh database in tests. In-memory SQLite cannot be read by an external dump process and fails explicitly. Enable `database-mysql` or `database-postgres` for typed connection settings for those drivers. Live MySQL, MariaDB, PostgreSQL and S3 services are not exercised by this package's tests.
- Backup events use Laravel's real typed event dispatcher. Mail notifications use Laravel's real notification and mail pipeline. Laravel has log, Resend and optional SES mail transports, but no SMTP transport. Other channels belong in application event listeners.
- The package retains its 31 notification catalogs because the framework has no localization API. These are package message content, not a replacement translation service.
- `--isolated` uses Laravel cache locks. The default memory store coordinates only one application process; use a shared database/Redis cache for multiple processes or servers. The lease is 24 hours, so keep each command below that duration.

Read [installation and setup](docs/installation-and-setup.md), [notifications](docs/sending-notifications/overview.md), [integration notes](FRAMEWORK-ADDITIONS.md), [PHP differences](PARITY.md) and [testing](TESTING.md).

## Development

Install `sqlite3`, `gzip` and `bzip2`, then run `cargo test --locked --all-features`. Tests boot the real framework and execute real console commands and scheduled backups. They do not skip the native SQLite restore test.

This package has `publish = false`. Do not publish it or its documentation. See [LICENSE.md](LICENSE.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
