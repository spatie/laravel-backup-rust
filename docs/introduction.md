---
title: Introduction
weight: 1
---

This package creates a backup of your application. The backup is a zipfile that contains all files in the directories you specify along with a dump of your database. The backup can be stored on any of the filesystems you have configured. The package can also notify you via Mail, Slack or any notification provider when something goes wrong with your backups.

Feeling paranoid about backups? Don't be! You can backup your application to multiple filesystems at once.

Once installed, making a backup of your files and databases is very easy. Just run this command:

```bash
cargo run -- backup:run
```

In addition to making the backup, the package can also clean up old backups, monitor the health of the backups, and show an overview of all backups.

If you need to backup multiple servers, take a look at [our laravel-backup-server package](https://spatie.be/docs/laravel-backup-server/v4/introduction).
If you need to restore the database of your backup programatically, check out [wnx/laravel-backup-restore](https://github.com/stefanzweifel/laravel-backup-restore).

These packages target PHP applications and do not integrate with this crate.

## We have badges!

This package is not published on crates.io. Its license is [MIT](https://github.com/spatie/laravel-backup-rust/blob/main/LICENSE.md).
