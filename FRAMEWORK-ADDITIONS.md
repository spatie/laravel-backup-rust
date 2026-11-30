# Framework integration

The former bundled framework contracts and development runtime have been removed. The package depends on the unmodified crates.io release `laravel-rust` 0.1.0, imported as `laravel`. This document is private.

`BackupServiceProvider` implements Laravel's `ServiceProvider`, installs the typed backup config section, binds a `tokio::sync::Mutex<BackupManager>` in the container, and registers four real console commands. The manager resolves configuration from `laravel::config()`, disks from `laravel::storage` and connection settings from `laravel::db::manager()`. Register application overrides with `Application::configure().with_config(...)`.

The engine and lifecycle event methods are async. Files are streamed into real storage disks. Native dump processes run on Tokio's blocking pool; ZIP creation and verification are synchronous CPU/file work, so large archives can occupy a runtime worker. Dedicated console processes are recommended for backups. No nested Tokio runtime or synchronous cloud adapter remains.

The database bridge translates Laravel's connection settings into `spatie-db-dumper` builders. SQLite uses SQLx's actual URL parser and the application's base directory. Dumps use the first configured reader or otherwise the writer. Reader failover, sticky-session state, session initialization SQL and SQLx-only options are not reproduced by native command-line tools. Use `Lifecycle::dumping_database` to configure tool-specific options. Native processes cannot dump in-memory SQLite; that fails explicitly.

All lifecycle events go through `laravel::event::dispatch` as `spatie_backup::notifications::Event`. Mutable manifest/dumper/ZIP hooks remain package-specific because observational events do not grant mutable access to the running job. Mail is a real Laravel `Notification` implementing `ToMail`; recipients implement `ReceivesMail`. Tests use the actual log transport as well as Laravel's own mail capture for rendered-message assertions.

`--isolated` uses `laravel::cache::lock` with a 24-hour lease and owned release on normal errors or cancellation. Run, cleanup, monitoring and listing share the lock key. Memory cache does not coordinate separate processes. Configure a shared database or Redis store for that. Laravel's console signal traps set the backup cancellation flag for Ctrl+C and, on Unix, SIGTERM. Signal callbacks run when the command yields; synchronous ZIP work and native processes are not forcibly interrupted. Temporary directories are cleaned on normal unwinding, not after SIGKILL or power loss.

Scheduling uses Laravel's `with_schedule` registration and `schedule:run`. Logging uses `tracing` through Laravel's logging subscriber. The old custom scheduler, file locks, reporters and `BACKUP_HOST_CONFIG` do not exist anymore.

## Gaps handled explicitly

- No SMTP mail in 0.1.0. Configure the real log, Resend or optional SES transport instead. No `lettre` adapter remains.
- No Azure/GCS storage driver in 0.1.0. Local and optional S3 use the framework's implementations. Other storage drivers must be added to the framework rather than hidden behind another backup disk trait.
- No localization service. The original 31 catalogs remain private package content with English fallback.
- Built-in backup notifications currently support mail. For Slack or another channel, listen to the backup event and send your own Laravel notification. Unknown channel names fail rather than being silently discarded.
- No per-write metadata/header option in the framework disk API. The old backup-specific `backup_options` map is removed; configure storage policy on the real disk/provider.

No upstream framework source has been modified, copied into this package or patched in Cargo.
