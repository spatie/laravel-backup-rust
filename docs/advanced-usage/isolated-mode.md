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

The package uses Laravel's real cache lock `spatie-backup`, with a 24-hour lease shared by all four commands. Configure a shared database or Redis cache store before relying on isolation across processes or servers. The default memory cache coordinates only one application process. A command running longer than the lease may overlap another process. Normal completion, errors and cancellation release the lock through Laravel's lock guard.

The following commands support the `--isolated` option:

- `backup:run`
- `backup:clean`
- `backup:monitor`
- `backup:list`
