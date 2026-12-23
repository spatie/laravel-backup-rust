---
title: Taking backups
weight: 1
---

## Run a backup

- Use your application's `backup:run` console command, or the bundled binary shown below.
- Install the native database dump tools before running a database backup.
- Select configured disks and connection names. Package JSON files configure policy, not Laravel's disk or connection definitions.

```sh
cargo run -- backup:run
cargo run -- backup:run --only-to-disk=backups
cargo run -- backup:run --only-db --db-name=sqlite
cargo run -- backup:run --only-files
```

- Monitoring does not distinguish partial archives from full backups. Keep partial backups in a separate backup directory if you monitor both.
- Archives default to `<backup.name>/<YYYY-MM-DD-HH-MM-SS>.zip` using `backup.timezone`.
- Override the filename, suffix, directory or source exclusions for a single run:

```sh
cargo run -- backup:run --filename=my-backup.zip
cargo run -- backup:run --filename-suffix=extra
cargo run -- backup:run --destination-path=custom/path
cargo run -- backup:run --exclude=storage/logs --exclude=storage/debugbar
```

- Filenames must be ZIP basenames. Destination directories must be relative logical paths without `.` or `..` components.
- Source and exclusion paths resolve against `config.app.base_path` when commands execute.
- Timeouts use seconds. Cancellation and timeouts are checked between files, inside file-copy loops and before publication; native dump processes receive a timeout too.
- Configure retry attempts or suppress notification delivery without disabling events:

```sh
cargo run -- backup:run --timeout=600 --tries=3
cargo run -- backup:run --disable-notifications
cargo run -- backup:run --config=config/backup_uploads.json
```

## Choose sources and destinations

- Include files, directories or glob patterns in `source.files.include`.
- Exclude paths and their descendants in `source.files.exclude`. Temporary backup directories and local backup destinations are excluded automatically.
- An existing literal path takes precedence over glob syntax for both includes and exclusions. For example, `Shop [staging]` selects that directory without matching `Shop s`. A pattern such as `Shop [staging]/*.log` still uses glob syntax.
- Source filenames retain leading and trailing spaces. Archive entry validation rejects control characters, including tabs and line breaks.
- Symbolic links are not followed by default. Permission errors fail the backup unless unreadable directories are explicitly ignored; symlink cycles and other traversal errors still fail.
- `relative_path` strips a directory prefix from entry names. `None` uses absolute path components without the filesystem root or drive prefix.
- Database names refer to Laravel connections. The provider defaults to the application's default connection.
- Configure remote disks in Laravel, then add their names to `destination.disks`. Keep at least one backup away from the application host.

```rust
use spatie_backup::Config;

let mut config = Config::default();
config.backup.name = "invoices".into();
config.backup.source.files.include = vec!["app".into(), "storage/uploads".into()];
config.backup.source.files.exclude = vec!["storage/logs".into()];
config.backup.source.files.relative_path = Some(".".into());
config.backup.source.databases = Some(vec!["sqlite".into()]);
config.backup.destination.disks = vec!["local".into(), "offsite".into()];
config.backup.verify_backup = true;
# config.validate()?;
# assert_eq!(config.backup.destination.disks, ["local", "offsite"]);
# Ok::<(), spatie_backup::Error>(())
```

## Publication and failures

- The job creates dumps and a ZIP in a unique temporary directory, then streams the ZIP to each disk.
- Temporary files are removed when the job returns, including on error. Allow enough local disk space for both dumps and the archive.
- `verify_backup = true` reads each entry before publication to check decryption, integrity and entry count.
- Destination writes fail fast by default. Set `destination.continue_on_failure = true` to try every disk and report individual failures. At least one disk must succeed.
- `Error::Destination` identifies a failed disk and retains the underlying error. `Error::NoSuccessfulDestination` means all attempted disks failed with continuation enabled.
- A failed run does not roll back archives already published to other disks. A timeout is not an atomic rollback of in-flight storage writes.
- Configure [notifications](../sending-notifications/overview.md) and test restoring your backups regularly.
