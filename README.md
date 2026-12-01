# Application backups

- Create ZIP archives of application files and native database dumps.
- Publish archives to Laravel storage disks, remove old backups and monitor backup health.
- Use `laravel-rust` 0.1.0, Rust 1.99+ and a C compiler for SQLite. Install the native dump tool for each database being backed up.

## Installation

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false, features = ["database-sqlite"] }
spatie-laravel-backup = { git = "https://github.com/spatie/laravel-backup-rust" }
```

- Import the crate as `spatie_backup`.
- Setup uses `spatie-laravel-package-tools`; database dumps use `spatie-db-dumper`. All dependencies are public.
- The package is not published to crates.io. Pin Git dependencies to a commit in your application's lockfile.

## Integration

- Register the provider and edit its typed section with `section_mut::<Config>()` to preserve environment-backed defaults.
- Configure database connections, disks, mail transports and scheduling through Laravel.
- This example constructs an application without running commands. Use `.run()` instead of `.create()` in your application's `main`.

```rust
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{service_provider, Config};

# fn main() {
let app = laravel::Application::configure()
#       .replace_env(laravel::config::Env::default())
#       .with_env("BACKUP_ARCHIVE_PASSWORD", "doctest-only-password")
        .with_providers(|providers| { providers.add(service_provider()); })
        .with_config(|config, _| {
            config.database.add_connection("sqlite", ConnectionConfig::new("sqlite://database/app.sqlite?mode=rwc"));
            config.filesystems.add_disk("backups", LocalDisk::new("storage/backups"));

            let backup = config.section_mut::<Config>();
            backup.backup.source.databases = vec!["sqlite".into()];
            backup.backup.source.files.include = vec!["app".into(), "database".into()];
            backup.backup.destination.disks = vec!["backups".into()];
            backup.monitor_backups[0].disks = vec!["backups".into()];
        })
        .with_schedule(|schedule, _| {
            schedule.command("backup:clean --isolated").daily_at("01:00");
            schedule.command("backup:run --isolated").daily_at("01:30");
            schedule.command("backup:monitor").daily_at("03:00");
        })
        .create();
# assert_eq!(app.config().section::<Config>().backup.password.as_deref(), Some("doctest-only-password"));
# drop(app);
# }
```

- Run `backup:run`, `backup:clean`, `backup:list` and `backup:monitor` through your application's console. `backup:list` prints JSON; an unhealthy monitor exits unsuccessfully.
- Run Laravel's `schedule:run` every minute to execute scheduled commands.
- The bundled binary boots a Laravel application. Its default connection uses `DB_CONNECTION` and `DATABASE_URL`; the local disk defaults to `storage/app/private`.
- `BACKUP_CONFIG` loads package JSON settings at startup. `--config path.json` selects package settings for one command. Neither replaces Laravel's database or disk definitions.
- Generate a config file before using the bundled binary. Set its source paths, disks and notification recipients. It includes the archive password when configured, so keep it out of version control.

```sh
cargo run --example config > backup.json
cargo run -- backup:run --config backup.json --only-files
```

## Storage, events and notifications

- Local disks are tested end to end. Enable `s3` for Laravel's S3 disk; remote storage behavior belongs to Laravel.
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

## Public API and errors

- Use `BackupManager::from_framework()` inside a Laravel application scope for programmatic commands.
- `FileSelection` and mutable `Manifest` hooks support fluent edits. Configuration remains typed Rust structs.
- `BackupCollection::new(entries)` sorts inventories newest first. `.iter()` borrows entries without exposing a mutable vector. Inventories are snapshots; read the destination again after storage changes.
- Fallible operations return `spatie_backup::Result`. Match `Error::Timeout`, `Error::Cancelled`, `Error::Destination` or `Error::NoSuccessfulDestination` when recovery depends on the cause. I/O, ZIP, glob, traversal and dump-task errors retain their sources.
- Custom `HealthCheck` implementations return `Result<(), HealthCheckError>`. Use `HealthCheckError::Custom(message)` for an application-defined rule.
- Dumper and compressor extension factories use `Box::new(closure)`. Lifecycle handlers remain shared with `Arc` because command-specific notification handlers reuse them.
- Config and manager debug output omit archive passwords, database credentials and webhook URLs. JSON configuration still contains configured secrets.

## Development

- Install `sqlite3`, `gzip` and `bzip2`.
- Run the checks below. Tests boot Laravel, execute console commands and restore native SQLite dumps. No tests contact S3.
- Every Markdown guide is discovered recursively and tested by rustdoc. `--all-targets` does not run doctests, so run them separately.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --all-features
```

- `publish = false` prevents accidental crates.io publication. Cargo registry packaging is unavailable while package-tools is an unpublished Git dependency.
- See [LICENSE.md](LICENSE.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
