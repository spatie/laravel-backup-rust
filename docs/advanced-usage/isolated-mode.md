---
title: Isolated mode
weight: 5
---

If your application's scheduler is running on multiple servers, you may limit the backup job to only execute on a single server.

To indicate that the task should run on only one server, you may use the `--isolated` option when running the task on your server:

```bash
cargo run -- backup:run --isolated
```

The first server to obtain the task will secure an atomic lock on the job to prevent other servers from running the same task at the same time.

> The included file lock adapter coordinates processes using the same lock directory. Multiple servers must share a filesystem with working cross-host advisory locks, or the host must supply an `AtomicLocks` implementation backed by a central lock service. Independent local directories do not coordinate servers.

The following commands support the `--isolated` option:

- `backup:run`
- `backup:clean`
- `backup:monitor`
