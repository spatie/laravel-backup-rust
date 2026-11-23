---
title: Introduction
weight: 1
---

This workspace gives package experiments a small runtime with replaceable backends. Package code depends on `spatie-laravel-contracts`; the application chooses `spatie-laravel-standin` for local execution.

```rust
use spatie_laravel_standin::{Application, JsonConfig};
use spatie_laravel_contracts::Runtime;

let app = Application::boot(JsonConfig::default(), &[])?;
assert!(app.commands().names().is_empty());
# Ok::<(), spatie_laravel_contracts::Error>(())
```

Start with [installation](installation-setup.md), then [providers](basic-usage/service-providers.md). Before building an integration, read the [limits](advanced-usage/limits.md). No package-specific permission rules, activity logger, media conversions, Ignition UI, or package-tools port is included.
