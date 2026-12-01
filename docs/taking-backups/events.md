---
title: Events
weight: 2
---

- Subscribe to types in `spatie_backup::events` with Laravel's event dispatcher.
- The `notifications::Event` envelope is also dispatched for listeners that handle all event kinds.
- Events observe job state. Use `Lifecycle` hooks to modify a dumper, manifest or ZIP before publication.

```rust
use spatie_backup::events::BackupWasSuccessful;

let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(spatie_backup::service_provider()); })
    .with_events(|events, _| {
        events.listen(|event: laravel::event::Event<BackupWasSuccessful>| async move {
            tracing::info!(disk = %event.disk_name, backup = %event.backup_name, "Backup stored");
        });
    })
    .create();
# drop(app);
```

## BackupWasSuccessful

- Fired once for each destination that accepts the archive.
- `disk_name` and `backup_name` identify the disk and logical backup directory.
- `backup_summary` contains a fresh inventory summary, or an `error` field if the inventory cannot be read.

## BackupHasFailed

- Fired after a failed backup exhausts its retries, or immediately for a failed disk when `continue_on_failure` is enabled.
- `error` describes the failure.
- `disk_name` and `backup_name` are optional when the failure cannot be attributed to a destination.

## BackupManifestWasCreated

- Fired after source selection, database dumps and the mutable manifest hook.
- `files` contains paths to the selected files, directories and generated dumps.
- Use `Lifecycle::manifest_was_created` to [add files](../advanced-usage/adding-extra-files-to-a-backup.md).

## BackupZipWasCreated

- Fired after ZIP creation and the mutable ZIP hook, before verification and publication.
- `path` identifies the temporary ZIP and is valid until the job returns.
- Use `Lifecycle::zip_was_created` to modify the ZIP.

## DumpingDatabase

- Fired after the mutable dumper hook, before native dump execution.
- `connection` and `database` identify the selected Laravel connection and database.
- Use `Lifecycle::dumping_database` to change native dump options.
