---
title: Backing up a non-laravel application
weight: 2
---

You can back up another application's files and databases using this package's bundled binary. The backup process itself still boots a real Laravel application.

To do so install this package on the same server where your application runs, using the [installation instructions](../installation-and-setup.md). In the `config/backup.json` configuration file specify the paths of the application you wish to backup in the `backup.source.files.include` key.

Configure the database through Laravel's `DB_CONNECTION` and `DATABASE_URL` environment variables or its real application config. `BACKUP_CONFIG` and `--config` only select the package's backup policy. There is no separate host configuration format.

When running `cargo run -- backup:run` on the command line, the application will be backed up.
