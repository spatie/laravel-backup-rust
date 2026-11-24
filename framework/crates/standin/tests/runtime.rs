use serde_json::json;
use spatie_laravel_contracts::{
    Command, CommandOutput, Config, Container, Error, Lifetime, Result, Runtime, ServiceProvider,
    bind, instance, resolve,
};
use spatie_laravel_standin::{Application, JsonConfig, LocalContainer};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn application_overrides_preserve_false_null_and_whole_nested_objects() -> Result<()> {
    let mut config = JsonConfig::default();
    config.set("demo.enabled", json!(false))?;
    config.set("demo.disk", json!(null))?;
    config.set("demo.nested", json!({"one": 9}))?;
    config.defaults(
        "demo",
        json!({"enabled": true, "disk": "local", "limit": 25, "nested": {"one": 1, "two": 2}}),
    )?;
    assert_eq!(
        config.get("demo"),
        Some(json!({"enabled": false, "disk": null, "limit": 25, "nested": {"one": 9}}))
    );
    assert_eq!(config.get("absent"), None);
    assert!(config.set("demo.enabled.child", json!(1)).is_err());
    assert!(config.set("demo..empty", json!(1)).is_err());
    assert!(config.defaults("demo", json!(7)).is_err());
    Ok(())
}

struct Reader;
struct Writer;

impl ServiceProvider for Reader {
    fn register(&self, _: &mut dyn Runtime) -> Result<()> {
        Ok(())
    }
    fn boot(&self, runtime: &mut dyn Runtime) -> Result<()> {
        let value = resolve::<String>(runtime.container())?;
        runtime
            .config_mut()
            .set("probe.booted", json!(value.as_str()))
    }
}

impl ServiceProvider for Writer {
    fn register(&self, runtime: &mut dyn Runtime) -> Result<()> {
        instance(runtime.container_mut(), "later provider".to_owned())
    }
}

#[test]
fn earlier_provider_can_boot_using_a_later_provider_and_apps_are_isolated() -> Result<()> {
    let app = Application::boot(JsonConfig::default(), &[&Reader, &Writer])?;
    assert_eq!(
        app.config().get("probe.booted"),
        Some(json!("later provider"))
    );
    assert!(Application::boot(JsonConfig::default(), &[&Reader]).is_err());
    assert!(Application::boot(JsonConfig::default(), &[&Writer, &Writer]).is_err());
    assert!(resolve::<String>(Application::default().container()).is_err());
    Ok(())
}

#[test]
fn service_lifetimes_and_scope_reset_have_distinct_ownership() -> Result<()> {
    struct Transient;
    struct Singleton;
    struct Scoped;
    let mut container = LocalContainer::default();
    bind(&mut container, Lifetime::Transient, |_| Ok(Transient))?;
    bind(&mut container, Lifetime::Singleton, |_| Ok(Singleton))?;
    bind(&mut container, Lifetime::Scoped, |_| Ok(Scoped))?;
    let transient = resolve::<Transient>(&container)?;
    let singleton = resolve::<Singleton>(&container)?;
    let scoped = resolve::<Scoped>(&container)?;
    assert!(!Arc::ptr_eq(&transient, &resolve::<Transient>(&container)?));
    assert!(Arc::ptr_eq(&singleton, &resolve::<Singleton>(&container)?));
    assert!(Arc::ptr_eq(&scoped, &resolve::<Scoped>(&container)?));
    container.reset_scope();
    assert!(Arc::ptr_eq(&singleton, &resolve::<Singleton>(&container)?));
    assert!(!Arc::ptr_eq(&scoped, &resolve::<Scoped>(&container)?));
    assert!(instance(&mut container, Singleton).is_err());
    Ok(())
}

#[test]
fn resolution_errors_do_not_poison_later_resolutions() -> Result<()> {
    struct Circular;
    struct Retried;
    let mut container = LocalContainer::default();
    bind(&mut container, Lifetime::Transient, |container| {
        resolve::<Circular>(container)?;
        Ok(Circular)
    })?;
    assert!(matches!(
        resolve::<Circular>(&container),
        Err(Error::Resolution(_))
    ));
    let attempts = Arc::new(AtomicUsize::new(0));
    let counter = attempts.clone();
    bind(&mut container, Lifetime::Singleton, move |_| {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error::Backend("retry me".into()));
        }
        Ok(Retried)
    })?;
    assert!(resolve::<Retried>(&container).is_err());
    let retried = resolve::<Retried>(&container)?;
    assert!(Arc::ptr_eq(&retried, &resolve::<Retried>(&container)?));
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    Ok(())
}

#[test]
fn singletons_cannot_capture_cached_scoped_values_through_transients() -> Result<()> {
    struct Scoped;
    struct Transient;
    struct Singleton;
    let mut container = LocalContainer::default();
    bind(&mut container, Lifetime::Scoped, |_| Ok(Scoped))?;
    bind(&mut container, Lifetime::Transient, |container| {
        resolve::<Scoped>(container)?;
        Ok(Transient)
    })?;
    bind(&mut container, Lifetime::Singleton, |container| {
        resolve::<Transient>(container)?;
        Ok(Singleton)
    })?;
    resolve::<Scoped>(&container)?;
    assert!(matches!(
        resolve::<Singleton>(&container),
        Err(Error::Resolution(_))
    ));
    resolve::<Transient>(&container)?;
    Ok(())
}

#[test]
fn a_panicking_factory_does_not_poison_later_resolutions() -> Result<()> {
    struct Retried;
    let mut container = LocalContainer::default();
    let attempts = Arc::new(AtomicUsize::new(0));
    bind(&mut container, Lifetime::Singleton, move |_| {
        assert_ne!(attempts.fetch_add(1, Ordering::SeqCst), 0, "factory panic");
        Ok(Retried)
    })?;
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| resolve::<Retried>(
            &container
        )))
        .is_err()
    );
    let retried = resolve::<Retried>(&container)?;
    assert!(Arc::ptr_eq(&retried, &resolve::<Retried>(&container)?));
    Ok(())
}

struct ScopeCommand;

impl Command for ScopeCommand {
    fn name(&self) -> &'static str {
        "probe:scope"
    }
    fn run(&self, runtime: &dyn Runtime, args: &[String]) -> Result<CommandOutput> {
        let state = resolve::<AtomicUsize>(runtime.container())?;
        Ok(CommandOutput {
            exit_code: 7,
            stdout: format!(
                "{}:{}",
                args.join("/"),
                state.fetch_add(1, Ordering::SeqCst)
            ),
        })
    }
}

#[test]
fn commands_preserve_arguments_exit_codes_and_reset_scoped_state() -> Result<()> {
    let mut app = Application::default();
    bind(app.container_mut(), Lifetime::Scoped, |_| {
        Ok(AtomicUsize::new(41))
    })?;
    app.commands_mut().register(Arc::new(ScopeCommand))?;
    assert!(app.commands_mut().register(Arc::new(ScopeCommand)).is_err());
    let output = app.run("probe:scope", &["alpha".into(), "--flag".into()])?;
    assert_eq!(
        output,
        CommandOutput {
            exit_code: 7,
            stdout: "alpha/--flag:41".into()
        }
    );
    assert_eq!(app.run("probe:scope", &[])?.stdout, ":41");
    assert!(app.run("missing", &[]).is_err());
    Ok(())
}
