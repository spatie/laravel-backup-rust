---
title: Service providers
weight: 1
---

A provider has a registration phase and a boot phase. All providers register in input order before any provider boots. A boot method can resolve services registered by a later provider. Registration errors stop startup; the partial application is discarded. External side effects performed by providers are not rolled back.

```rust
use spatie_laravel_contracts::{Result, Runtime, ServiceProvider, instance, resolve};
use spatie_laravel_standin::{Application, JsonConfig};

struct DemoProvider;
impl ServiceProvider for DemoProvider {
    fn register(&self, runtime: &mut dyn Runtime) -> Result<()> {
        instance(runtime.container_mut(), String::from("hello"))
    }
    fn boot(&self, runtime: &mut dyn Runtime) -> Result<()> {
        assert_eq!(resolve::<String>(runtime.container())?.as_str(), "hello");
        Ok(())
    }
}
let app = Application::boot(JsonConfig::default(), &[&DemoProvider])?;
# Ok::<(), spatie_laravel_contracts::Error>(())
```

Discovery is explicit. No Composer discovery, reflection, package manifest DSL, asset publishing, or PHP service provider emulation is involved. Register a provider once; duplicate service and command bindings return errors instead of replacing earlier registrations.
