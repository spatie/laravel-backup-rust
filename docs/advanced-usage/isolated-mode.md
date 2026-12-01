---
title: Isolated mode
weight: 5
---

- Add `--isolated` to coordinate commands through a Laravel cache lock:

```bash
cargo run -- backup:run --isolated
```

- The first command to acquire the lock runs; a competing command exits without running.
- Use `--isolated=75` to return a specific exit code when the lock is held. The default is zero.
- All four commands share the lock name `spatie-backup` with a 24-hour lease. A command running longer than the lease may overlap another process.
- Configure a shared database or Redis cache store for coordination across processes or servers. The default memory store coordinates only one application process.
- Normal completion, errors and cancellation release the lock through Laravel's lock guard.
- Supported commands:

- `backup:run`
- `backup:clean`
- `backup:monitor`
- `backup:list`
