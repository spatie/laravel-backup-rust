---
title: Testing
weight: 20
---

- See [TESTING.md](../TESTING.md) for prerequisites, commands and coverage.
- Tests boot real Laravel applications and require `sqlite3`, `gzip` and `bzip2`. Native dump/restore tests run in the normal suite; no extra `--ignored` run or framework workspace is needed.

- Command tests run a real SQLite backup, extract and restore SQL, verify source file contents, clean expired backups, monitor health and run Laravel's scheduler.
- Mail tests exercise the log transport without external delivery. Live S3, SQL server and email-provider credentials are not required or used.
