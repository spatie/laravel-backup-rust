use serde_json::{Value, json};
use spatie_laravel_contracts::{
    Cache, Clock, Disk, Error, Event, Events, ExceptionRenderer, Gate, Job, Principal, Queue,
    Report, Reporter, Result,
};
use spatie_laravel_standin::adapters::{
    JsonExceptionRenderer, LocalEvents, LocalGate, MemoryCache, MemoryDisk, MemoryQueue,
    MemoryReporter,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[derive(Default)]
struct TestClock(AtomicU64);

impl Clock for TestClock {
    fn now(&self) -> Duration {
        Duration::from_secs(self.0.load(Ordering::SeqCst))
    }
}

#[test]
fn cache_expires_at_the_exact_deadline_and_forget_is_explicit() -> Result<()> {
    let clock = Arc::new(TestClock::default());
    let cache = MemoryCache::new(clock.clone());
    cache.put("short", json!([2, 7]), Duration::from_secs(10))?;
    cache.put("long", json!(false), Duration::from_secs(11))?;
    clock.0.store(9, Ordering::SeqCst);
    assert_eq!(cache.get("short")?, Some(json!([2, 7])));
    clock.0.store(10, Ordering::SeqCst);
    assert_eq!(cache.get("short")?, None);
    assert_eq!(cache.get("long")?, Some(json!(false)));
    cache.forget("long")?;
    assert_eq!(cache.get("long")?, None);
    cache.put("zero", Value::Null, Duration::ZERO)?;
    assert_eq!(cache.get("zero")?, None);
    Ok(())
}

#[test]
fn policies_receive_guard_tenant_and_resource_and_unknown_abilities_deny() -> Result<()> {
    let mut gate = LocalGate::default();
    gate.define(
        "view",
        Box::new(|principal, resource| {
            Ok(principal.guard == "web"
                && principal.tenant.as_deref() == resource["tenant"].as_str()
                && principal.id == resource["owner"].as_str().unwrap())
        }),
    )?;
    let principal = Principal {
        id: "42".into(),
        guard: "web".into(),
        tenant: Some("acme".into()),
    };
    let resource = json!({"owner": "42", "tenant": "acme"});
    assert!(gate.allows(&principal, "view", &resource)?);
    assert!(!gate.allows(
        &Principal {
            guard: "api".into(),
            ..principal.clone()
        },
        "view",
        &resource
    )?);
    assert!(!gate.allows(
        &Principal {
            tenant: Some("other".into()),
            ..principal.clone()
        },
        "view",
        &resource
    )?);
    assert!(!gate.allows(&principal, "view", &json!({"owner":"43", "tenant":"acme"}))?);
    assert!(!gate.allows(&principal, "unknown", &resource)?);
    assert!(gate.define("view", Box::new(|_, _| Ok(true))).is_err());
    Ok(())
}

#[test]
fn disk_preserves_bytes_and_rejects_unsafe_logical_keys() -> Result<()> {
    let mut disk = MemoryDisk::default();
    disk.put("images/picture.bin", &[0, 255, 9, 128])?;
    assert_eq!(disk.get("images/picture.bin")?, [0, 255, 9, 128]);
    for path in [
        "",
        "/absolute",
        "../outside",
        "a/../b",
        "a//b",
        "a/./b",
        "C:drive",
        "a\\b",
        "a\0b",
    ] {
        assert!(disk.put(path, b"bad").is_err(), "{path:?}");
        assert!(disk.get(path).is_err(), "{path:?}");
        assert!(disk.delete(path).is_err(), "{path:?}");
    }
    disk.delete("images/picture.bin")?;
    assert!(matches!(
        disk.get("images/picture.bin"),
        Err(Error::NotFound(_))
    ));
    Ok(())
}

#[test]
fn queues_are_fifo_and_isolated_by_name() -> Result<()> {
    let mut queue = MemoryQueue::default();
    let first = Job {
        name: "first".into(),
        payload: json!({"id": 3}),
    };
    let second = Job {
        name: "second".into(),
        payload: json!({"id": 8}),
    };
    queue.push("slow", first.clone())?;
    queue.push("fast", second.clone())?;
    queue.push("slow", second.clone())?;
    assert_eq!(queue.pop("absent")?, None);
    assert_eq!(queue.pop("fast")?, Some(second.clone()));
    assert_eq!(queue.pop("slow")?, Some(first));
    assert_eq!(queue.pop("slow")?, Some(second));
    assert_eq!(queue.pop("slow")?, None);
    Ok(())
}

#[test]
fn event_dispatch_stops_on_error_and_does_not_call_unrelated_listeners() -> Result<()> {
    let received = Arc::new(Mutex::new(Vec::new()));
    let mut events = LocalEvents::default();
    let captured = received.clone();
    events.listen(
        "probe",
        Arc::new(move |event| {
            captured.lock().unwrap().push(event.payload.clone());
            Ok(())
        }),
    );
    events.listen(
        "probe",
        Arc::new(|_| Err(Error::Backend("listener failed".into()))),
    );
    events.listen("probe", Arc::new(|_| panic!("must stop on error")));
    events.listen("unrelated", Arc::new(|_| panic!("wrong event")));
    assert!(
        events
            .dispatch(&Event {
                name: "probe".into(),
                payload: json!({"value": 19})
            })
            .is_err()
    );
    assert_eq!(*received.lock().unwrap(), vec![json!({"value": 19})]);
    events.dispatch(&Event {
        name: "no-listeners".into(),
        payload: Value::Null,
    })?;
    Ok(())
}

#[test]
fn production_error_responses_do_not_expose_internal_details() -> Result<()> {
    let error = Error::Backend("private connection detail".into());
    let renderer = JsonExceptionRenderer;
    let production = renderer.render(&error, false);
    assert_eq!(production.status, 500);
    assert_eq!(production.body, json!({"message": "Server error"}));
    assert_eq!(
        renderer.render(&error, true).body,
        json!({"message":"backend failed: private connection detail"})
    );
    let mut reporter = MemoryReporter::default();
    let report = Report {
        message: error.to_string(),
        context: json!({"operation":"test"}),
    };
    reporter.report(report.clone())?;
    assert_eq!(reporter.reports(), &[report]);
    Ok(())
}
