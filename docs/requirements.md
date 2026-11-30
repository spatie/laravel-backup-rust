---
title: Requirements
weight: 3
---

Rust 1.99+, edition 2024, and a C compiler for SQLite. The package integrates with `laravel-rust` 0.1.0. The repository and these guides remain private and unpublished.

Install the native dump tools for your databases: `sqlite3` for SQLite, `mysqldump` for MySQL, `mariadb-dump` for MariaDB, `pg_dump` for PostgreSQL, or `mongodump` for a custom MongoDB dumper connection. The framework itself supports SQLite, MySQL/MariaDB and PostgreSQL, not MongoDB. Install `gzip`/`bzip2` when using those dump compressors. Allow enough temporary disk space for dumps and the ZIP.

Local disks are enabled by default. Enable the package's `s3` feature for Laravel's S3 disk. Azure/GCS disks are not supplied by the framework. Mail uses Laravel's log, Resend or optional SES transport; SMTP is not available. Additional notification channels use application event listeners.

The real-framework CI suite targets Linux, macOS and Windows, with a separate Rust 1.99 MSRV job on Linux. Local validation on Linux does not establish macOS/Windows compatibility or live cloud/server delivery.
