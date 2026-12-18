---
title: Requirements
weight: 3
---

- Rust 1.99+, edition 2024, and a C compiler for SQLite. The package requires `laravel-rust >=0.3.0, <1.0` and `spatie-laravel-package-tools >=0.1.10, <1.0`. This release is version 0.1.9.
- Select at least one database backend in your application. Laravel's database crate requires a concrete driver; this package deliberately enables none by default. Enable this package's matching `database-sqlite`, `database-mysql` or `database-postgres` feature for typed connection adapters.

- Install the native dump tools for your databases: `sqlite3` for SQLite, `mysqldump` for MySQL, `mariadb-dump` for MariaDB, `pg_dump` for PostgreSQL, or `mongodump` for a custom MongoDB dumper connection.
- The framework itself supports SQLite, MySQL/MariaDB and PostgreSQL, not MongoDB.
- Install `gzip`/`bzip2` when using those dump compressors. Allow enough temporary disk space for dumps and the ZIP.

- Local disks are enabled by default. Enable the package's `s3` feature for Laravel's S3 disk. Azure/GCS disks are not supplied by the framework.
- Mail uses Laravel's log, Resend or optional SES transport; SMTP is not available. Slack, Discord and JSON webhook notifications use native Laravel channels.

- CI targets Linux, macOS and Windows, with a separate Rust 1.99 MSRV job on Linux. Local validation on Linux does not establish macOS/Windows compatibility or live cloud/server delivery.
