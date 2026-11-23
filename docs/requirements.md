---
title: Requirements
weight: 3
---

This backup package requires **Rust 1.89 or higher** and uses the Rust 2024 edition. Linux, macOS and Windows are supported by the CI configuration.

The package needs free disk space where it can create backups. Ensure that you have **at least** as much free space as the total size of the files you want to backup.

Make sure `mysqldump` is installed on your system if you want to backup MySQL databases.

Make sure `mariadb-dump` is installed on your system if you want to backup MariaDB databases.

Make sure `pg_dump` is installed on your system if you want to backup PostgreSQL databases.

Make sure `sqlite3` is installed on your system if you want to backup SQLite databases.

Make sure `mongodump` is installed on your system if you want to backup Mongo databases.

The Slack, Discord and generic webhook channels are included. Mail requires a configured SMTP transport. Cloud disks use the credentials supported by their provider's environment configuration.
