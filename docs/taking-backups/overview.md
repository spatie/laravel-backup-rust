---
title: Taking backups
weight: 1
---

You can backup your app by running:

```bash
cargo run -- backup:run
```

If you want to backup to a specific disk instead of all disks, run:

```bash
cargo run -- backup:run --only-to-disk=name-of-your-disk
```

If you only need to backup the db, run:

```bash
cargo run -- backup:run --only-db
```

If you only need to backup the files, and want to skip dumping the databases, run:

```bash
cargo run -- backup:run --only-files
```

You can set a custom filename for the backup zip:

```bash
cargo run -- backup:run --filename=my-backup.zip
```

Or append a suffix to the default filename:

```bash
cargo run -- backup:run --filename-suffix=-extra
```

You can exclude additional directories or files at runtime:

```bash
cargo run -- backup:run --exclude=storage/logs --exclude=storage/debugbar
```

You can override the backup destination path:

```bash
cargo run -- backup:run --destination-path=custom/path
```

To disable notifications for a specific run:

```bash
cargo run -- backup:run --disable-notifications
```

You can set a timeout (in seconds) for the backup process:

```bash
cargo run -- backup:run --timeout=600
```

You can configure the number of retry attempts:

```bash
cargo run -- backup:run --tries=3
```

To run a backup with a specific configuration file:

```bash
cargo run -- backup:run --config=config/backup_database.json
```

> Be very careful with `--only-db` and `--only-files`. When monitoring backups, the package **does not** make a distinction between full backups and a backup which only contains files or databases. It may be the case that you will not be able to recover from a partial backup.

## Configuration

### Determining the content of the backup

This section of the configuration determines which files and databases will be backed up. Most options should be self explanatory.

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
// The name of this application. You can use this name to monitor the backups.
config.backup.name = std::env::var("APP_NAME").unwrap_or_else(|_| "laravel-backup".into());
// The list of directories and files that will be included in the backup.
config.backup.source.files.include = vec![std::env::current_dir()?];
// These directories and files will be excluded from the backup.
// Directories used by the backup process will automatically be excluded.
config.backup.source.files.exclude = vec!["vendor".into(), "node_modules".into(), "storage/framework".into()];
// Determines if symlinks should be followed.
config.backup.source.files.follow_links = false;
// Determines if it should avoid unreadable folders.
config.backup.source.files.ignore_unreadable_directories = false;
// This path is used to make directories in resulting zip-file relative.
// Set to None to include the complete absolute path.
config.backup.source.files.relative_path = None;
// The names of the connections to the databases that should be backed up.
// MySQL, PostgreSQL, SQLite and Mongo databases are supported.
config.backup.source.databases = vec![std::env::var("DB_CONNECTION").unwrap_or_else(|_| "mysql".into())];
// The disk names on which the backups will be stored.
config.backup.destination.disks = vec!["local".into()];
# config.validate()?;
# assert_eq!(config.backup.destination.disks, ["local"]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The specified databases will be dumped and, together with the selected files, zipped. The zip file will be named `<specified name in configuration>/<Y-m-d-H-i-s>.zip`.

The more files you need to backup, the bigger the zip will become. Make sure there's enough free space on your disk to create the zip file. After the source zip file has been copied to all destinations, it will be deleted.

### Running backups with a specific configuration

If you want to back up different areas of your application separately, for example with different schedules, database connections, filesystem disks, or cleanup settings, you can create custom backup configuration files.

#### Example

Additional config files placed in the `config/` directory:

- `config/backup_database.json`
- `config/backup_invoices.json`
- `config/backup_uploads.json`

You can then run backups and cleanup commands individually:

```bash
cargo run -- backup:run --config=config/backup_database.json
cargo run -- backup:clean --config=config/backup_database.json

cargo run -- backup:run --config=config/backup_invoices.json
cargo run -- backup:clean --config=config/backup_invoices.json

cargo run -- backup:run --config=config/backup_uploads.json
cargo run -- backup:clean --config=config/backup_uploads.json
```

This allows full flexibility in scheduling, retention, and target destinations for each backup scope.

### Determining the destination of the backup

The zipped backup can be copied to one or more filesystems. This section of the configuration is where you specify those destination filesystems.

```rust
# use spatie_backup::Config;
# let mut config = Config::default();
// The disk names on which the backups will be stored.
config.backup.destination.disks = vec!["local".into()];
# assert_eq!(config.backup.destination.disks, ["local"]);
```

The default value of `config.backup.destination.disks` is a vector with only one key: `local`. Beware! If you only use the local disk to take backups and that disk crashes you will have nothing left but tears. Having a backup is not the same as having a backup strategy!

We highly recommend that you configure some extra disks in your host and add them as destination filesystems for the backup. Those disks should use external servers or services (such as S3).

If you need to pass extra options to the underlying disk driver, you can do so by adding a `backup_options` map to the configuration of that disk. In most cases this is not needed.

```rust
# use spatie_backup::Storage;
# let mut storage = Storage::default();
storage.backup_options.insert("s3".into(), std::collections::BTreeMap::from([
    // add extra options here
]));
# assert!(storage.backup_options["s3"].is_empty());
```

Set `continue_on_failure` to `true` to continue copying the zip file to other configured filesystems when one destination fails. The default is to fail on the first error.

## Get notifications when a backup goes wrong

You can receive a notification when a backup goes wrong. Read the section on [notifications](../sending-notifications/overview.md) to find out more.
