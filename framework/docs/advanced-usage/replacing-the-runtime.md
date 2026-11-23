---
title: Replacing the runtime
weight: 1
---

Keep package imports limited to `spatie-laravel-contracts`. A future integration crate implements `Runtime`, `Config`, `Container`, `Commands`, and the infrastructure traits against the actual framework. The application selects that crate instead of the stand-in. `Models` works against `dyn Database`; migrations use `Table` descriptions rather than embedding SQLite SQL in package code.

A consumer does not need to change when its cache changes:

```rust
use serde_json::{Value, json};
use spatie_laravel_contracts::{Cache, Result};

fn cached_title(cache: &dyn Cache) -> Result<Option<Value>> { cache.get("demo:title") }

// A small read-only example adapter for a value supplied by another system.
struct FixedCache;
impl Cache for FixedCache {
    fn get(&self, key: &str) -> Result<Option<Value>> {
        Ok((key == "demo:title").then(|| json!("From another backend")))
    }
    fn put(&self, _: &str, _: Value, _: std::time::Duration) -> Result<()> {
        Err(spatie_laravel_contracts::Error::Invalid("read-only".into()))
    }
    fn forget(&self, _: &str) -> Result<()> {
        Err(spatie_laravel_contracts::Error::Invalid("read-only".into()))
    }
}
assert_eq!(cached_title(&FixedCache)?, Some(json!("From another backend")));
# Ok::<(), spatie_laravel_contracts::Error>(())
```

## Check the real framework before replacing anything

1. Compare provider ordering, service lifetimes, configuration merge rules, command errors, and request/job scope ownership with the real API. Translate them in the integration crate or revise these provisional contracts where translation would lose behavior.
2. Run the public-interface tests against the new implementations, especially missing services, expiry boundaries, deny-by-default policies, migrations, and rollback. Add coverage for the framework's concurrency and request lifecycle; the local runtime cannot validate them.
3. Replace SQLite with a `Database` adapter. Map schemas, generated ids, JSON/null behavior, pagination, unique constraints, and transaction errors deliberately. Check production SQL dialects separately.
4. Replace the in-memory disk, queue, cache, and reporter. Define retries, acknowledgement, locking, limits, redaction, and after-commit delivery before relying on them in production.
5. Add HTTP, routing, middleware, views, assets, logging/query instrumentation, and diagnostics integration where a selected package needs them. Those have no stand-in implementation.

This boundary reduces the code that needs rewriting. It cannot guarantee a drop-in swap with an unavailable API. In particular, the synchronous interfaces, integer model ids, lack of automatic relationships, and type-erased local container are assumptions that may need to change. Do not copy the stand-in's implementation into package code to work around a missing contract.
