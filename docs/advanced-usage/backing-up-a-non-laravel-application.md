---
title: Backing up a non-laravel application
weight: 2
---

- Use the bundled binary on the same server as the application being backed up. The backup process still boots a Laravel application.
- Follow the [installation instructions](../installation-and-setup.md) and generate a package configuration file.
- Set `backup.source.files.include` to the target application's paths.
- Configure its database through Laravel's `DB_CONNECTION` and `DATABASE_URL` environment variables or application config. `BACKUP_CONFIG` and `--config` only select backup policy; they do not define connections or disks.
- Select a backend feature when compiling the bundled binary. For SQLite, run the backup with the configured policy:

```sh
cargo run --features database-sqlite -- backup:run --config=config/backup.json
```
