---
title: Config and services
weight: 2
---

`Config` accepts dotted keys. `defaults` merges one package namespace at the top level, like a shallow `mergeConfigFrom`: an application value wins, including false, null, empty arrays, and whole nested objects. It does not recursively fill missing nested keys. Load environment values in the application's configuration step, not in package code. Missing values return `None`; an explicit JSON null returns `Some(Value::Null)`.

```rust
use serde_json::json;
use spatie_laravel_contracts::{Config, Container, Lifetime, bind, resolve};
use spatie_laravel_standin::{JsonConfig, LocalContainer};

let mut config = JsonConfig::default();
config.set("demo.disk", json!(null))?;
config.defaults("demo", json!({"disk": "local", "enabled": true}))?;
assert_eq!(config.get("demo.disk"), Some(json!(null)));

let mut container = LocalContainer::default();
bind(&mut container, Lifetime::Scoped, |_| Ok(String::from("request state")))?;
assert_eq!(resolve::<String>(&container)?.as_str(), "request state");
container.reset_scope();
# Ok::<(), spatie_laravel_contracts::Error>(())
```

`bind` accepts a factory that can resolve other typed services. Transients create a new value on every resolution. Singletons live for the application lifetime; scoped values live until `reset_scope`. `Application::run` resets scope before each command. A web adapter must reset or create a scope for every request or job. Do not retain scoped `Arc`s across that boundary. The container rejects circular dependencies and resolution of a scoped service while constructing a singleton, including through transient dependencies.

`resolve::<T>` is explicit facade access. It takes a container rather than consulting global state, so separate applications cannot share bindings accidentally. For a trait service, register and resolve `Arc<dyn Trait>` as `T`. The returned outer `Arc` is the container's ownership handle; Rust autoderef exposes the trait methods.

The stand-in container is synchronous and local to one thread. Factory errors propagate and are not cached. Factories must return `Result` rather than panic; discard an application after a factory panic. No automatic constructor injection, rebinding, decorators, PHP aliases, or dynamic facade methods are provided.
