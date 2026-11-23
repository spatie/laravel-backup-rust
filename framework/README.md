# Rust package integration stand-in

A local workspace for trying package integrations before choosing a framework adapter. This is experimental code, not Laravel, not a Laravel API specification, and not a conversion of any Spatie package. Both crates have `publish = false`.

- `spatie-laravel-contracts` contains package-facing traits, typed service access, and explicit model persistence. It has no dependency on the stand-in.
- `spatie-laravel-standin` implements a small synchronous runtime, SQLite persistence, and in-memory infrastructure for tests.

The design follows [rust-crawler](https://github.com/spatie/rust-crawler): Rust 2024, MSRV 1.89, replaceable traits, typed errors, integration tests, strict Clippy, and executable Markdown examples. It does not depend on the crawler.

```rust
use serde_json::json;
use spatie_laravel_contracts::{Config, Runtime};
use spatie_laravel_standin::{Application, JsonConfig};

let mut config = JsonConfig::default();
config.set("demo.enabled", json!(false))?;
config.defaults("demo", json!({"enabled": true, "limit": 25}))?;
let app = Application::boot(config, &[])?;
assert_eq!(app.config().get("demo.enabled"), Some(json!(false)));
assert_eq!(app.config().get("demo.limit"), Some(json!(25)));
# Ok::<(), spatie_laravel_contracts::Error>(())
```

## Run locally

From this directory, with Rust and a C compiler for bundled SQLite installed:

```sh
cargo install --locked cargo-audit --version 0.23.0
cargo run --locked --bin standin-artisan -- list
cargo run --locked --bin standin-artisan -- health:check
./scripts/check
```

Read [installation and setup](docs/installation-setup.md), [service providers](docs/basic-usage/service-providers.md), and [replacing the runtime](docs/advanced-usage/replacing-the-runtime.md). The [limits](docs/advanced-usage/limits.md) page separates implemented behavior from future integration work.

## What works

Providers register before booting. JSON config preserves application overrides. Typed service bindings support transient, singleton, and scoped lifetimes. Commands run through a registry with output and exit codes. SQLite supports typed columns, unique constraints, JSON attributes, CRUD, equality filtering, pagination, transactional forward migrations, and rollback on errors. Explicit model repositories emit lifecycle events. Additional adapters cover events, TTL cache, deny-by-default authorization, byte storage, named job queues, error reports, and sanitized error responses.

These implementations are deliberately small. There is no HTTP server, Blade renderer, full Eloquent ORM, production queue worker, image processor, or PHP diagnostics engine. In-memory components are non-durable and unbounded; they are test fixtures, not production services. Compatibility with a different framework requires implementing and checking an adapter. That may expose contracts that need revision.

The base runtime sends no telemetry. This copy adds opt-in cloud disks and notification transports that send files and messages over the network when configured. Debug errors and captured reports can contain sensitive data; callers must redact them before storage or transmission. See [the package's framework additions](../FRAMEWORK-ADDITIONS.md).

## Quality checks

`scripts/check` runs formatting, a RustSec dependency audit, strict Clippy, workspace tests, doctests, and warning-free rustdoc. The audit requires `cargo-audit` and network access to update the advisory database; a missing tool or failed audit fails the check. `cargo +1.89.0 test --locked --workspace --all-targets` and `cargo +1.89.0 test --locked --workspace --doc` check the minimum toolchain separately. GitHub Actions runs Linux, Windows, macOS, MSRV, and dependency audit checks through `.github/workflows/quality.yml`.

This repository is private. Neither crate is published to crates.io, and both inherit `publish = false` from the workspace.

Licensed under [MIT](LICENSE.md).
