---
title: Testing
weight: 20
---

- See [TESTING.md](../TESTING.md) for prerequisites, commands and coverage.
- Tests boot real Laravel applications and require `sqlite3`, `gzip` and `bzip2`. Native dump/restore tests run in the normal suite; no extra `--ignored` run or framework workspace is needed.

- Build test applications with `Application::configure().for_testing(root)`, then add environment overrides with `with_envs`. Replacing the entire environment after `for_testing` discards its generated key and defaults. Tests that need a staging environment set `APP_ENV` explicitly without discarding the other testing defaults.

- Command tests run a real SQLite backup, extract and restore SQL, verify source file contents, clean expired backups, monitor health and run Laravel's scheduler.
- Mail tests exercise the log transport without external delivery. Live S3, SQL server and email-provider credentials are not required or used.

- Provider tests verify that final application database/name/environment changes reach the manager and that explicit overrides survive. Console tests travel to a non-current date and check generated archive names.
- Run `cargo check --locked --lib --no-default-features --features database-postgres` and repeat with `database-sqlite` and `database-mysql` to check optional typed adapters. CI additionally builds isolated consumers and rejects unrelated SQLx backends, so test-only SQLite cannot hide a forced backend.
- Select a database backend in your application; this package does not choose one for you. Compatibility CI covers Laravel Rust 0.3, 0.4 and latest with Package Tools >=0.1.10, <1.0.
