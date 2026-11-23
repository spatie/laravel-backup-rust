---
title: Testing
weight: 5
---

Use a new application, in-memory database, and adapter set for each test. The clock is injectable so expiry tests need no sleeps. Test your package against traits, then use the same assertions against another adapter.

```rust
use serde_json::json;
use spatie_laravel_contracts::Cache;
use spatie_laravel_standin::adapters::MemoryCache;
use std::time::Duration;

let cache = MemoryCache::default();
cache.put("demo:item", json!("ready"), Duration::from_secs(60))?;
assert_eq!(cache.get("demo:item")?, Some(json!("ready")));
cache.forget("demo:item")?;
assert_eq!(cache.get("demo:item")?, None);
# Ok::<(), spatie_laravel_contracts::Error>(())
```

`./scripts/check` runs all tests and compiles the README and code-bearing guide pages as doctests. Integration tests exercise real SQLite and a subprocess CLI, not mocked SQL. They cover lifetimes, provider ordering, failed startup, rollback and migration retry, typed model persistence and events, TTL boundaries, authorization context, byte paths, named queues, and error redaction.

Run `cargo tree -p spatie-laravel-contracts` to inspect the framework-independent dependency graph. The replacement example implements a cache without importing any stand-in type; the integration suite also swaps the adapter under an unchanged consumer.
