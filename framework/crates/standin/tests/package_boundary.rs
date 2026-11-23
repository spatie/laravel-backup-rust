mod consumer {
    use spatie_laravel_contracts::{
        Cache, Command, CommandOutput, Error, Result, Runtime, ServiceProvider, resolve,
    };
    use std::sync::Arc;

    pub struct ProbeProvider;
    struct ReadCachedTitle;

    impl ServiceProvider for ProbeProvider {
        fn register(&self, runtime: &mut dyn Runtime) -> Result<()> {
            runtime.commands_mut().register(Arc::new(ReadCachedTitle))
        }
    }

    impl Command for ReadCachedTitle {
        fn name(&self) -> &'static str {
            "probe:title"
        }
        fn run(&self, runtime: &dyn Runtime, _: &[String]) -> Result<CommandOutput> {
            let cache = resolve::<Arc<dyn Cache>>(runtime.container())?;
            let value = cache
                .get("probe:title")?
                .ok_or_else(|| Error::NotFound("title".into()))?;
            Ok(CommandOutput {
                exit_code: 0,
                stdout: value.to_string(),
            })
        }
    }
}

use serde_json::{Value, json};
use spatie_laravel_contracts::{Cache, Error, Result, Runtime, instance};
use spatie_laravel_standin::{Application, JsonConfig, adapters::MemoryCache};
use std::{sync::Arc, time::Duration};

struct OtherCache;

impl Cache for OtherCache {
    fn get(&self, key: &str) -> Result<Option<Value>> {
        Ok((key == "probe:title").then(|| json!("replacement backend")))
    }
    fn put(&self, _: &str, _: Value, _: Duration) -> Result<()> {
        Err(Error::Invalid("read-only".into()))
    }
    fn forget(&self, _: &str) -> Result<()> {
        Err(Error::Invalid("read-only".into()))
    }
}

#[test]
fn unchanged_contract_only_consumer_runs_with_two_different_cache_adapters() -> Result<()> {
    let cache = MemoryCache::default();
    cache.put(
        "probe:title",
        json!("memory backend"),
        Duration::from_secs(60),
    )?;
    for (cache, expected) in [
        (Arc::new(cache) as Arc<dyn Cache>, json!("memory backend")),
        (
            Arc::new(OtherCache) as Arc<dyn Cache>,
            json!("replacement backend"),
        ),
    ] {
        let mut app = Application::boot(JsonConfig::default(), &[&consumer::ProbeProvider])?;
        instance(app.container_mut(), cache)?;
        let output = app.run("probe:title", &[])?;
        assert_eq!(output.exit_code, 0);
        assert_eq!(serde_json::from_str::<Value>(&output.stdout)?, expected);
    }
    Ok(())
}
