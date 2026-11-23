---
title: Backing up a non-laravel application
weight: 2
---

This package can backup applications without a framework as well.

To do so install this package on the same server where your application runs, using the [installation instructions](../installation-and-setup.md). In the `config/backup.json` configuration file specify the paths of the application you wish to backup in the `backup.source.files.include` key.

Do not forget to configure the database as well. In your host configuration put the credentials of the database used by the application.

When running `cargo run -- backup:run` on the command line, the application will be backed up.
