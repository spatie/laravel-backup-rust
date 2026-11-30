---
title: Introduction
weight: 1
---

This private package creates a ZIP containing the application files you select and a native database dump. It writes backups to real Laravel storage disks and can notify you through Laravel mail. Other channels belong in application listeners. See the installation guide for the real provider, configuration and scheduler setup.

Feeling paranoid about backups? Don't be! You can backup your application to multiple filesystems at once.

Once installed, making a backup of your files and databases is very easy. Just run this command:

```bash
cargo run -- backup:run
```

In addition to making the backup, the package can also clean up old backups, monitor the health of the backups, and show an overview of all backups.

## We have badges!

This package is not published on crates.io. Its license is [MIT](https://github.com/spatie/laravel-backup-rust/blob/main/LICENSE.md).
