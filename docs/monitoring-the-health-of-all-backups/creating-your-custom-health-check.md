---
title: Creating your custom health check
weight: 2
---

You can create your own custom health check by implementing `HealthCheck`.

That trait contains one method that you should implement.

```rust
# use spatie_backup::{BackupCollection, monitor::HealthCheck};
# use chrono::{DateTime, Utc};
# struct YourHealthCheck;
# impl HealthCheck for YourHealthCheck {
fn check_health(&self, backups: &BackupCollection, now: DateTime<Utc>, threshold: f64) -> Result<(), String> {
    // ...
#     let _ = (backups, now, threshold);
#     Ok(())
}
# }
# assert!(YourHealthCheck.check_health(&BackupCollection::default(), Utc::now(), 1.0).is_ok());
```

If your check determines that the backup is not healthy it should return an `Err` containing a message. Return `Ok(())` when healthy.

You should register your custom health check in `manager.checks` and put its name and threshold in the `health_checks` key of the configuration file.

To see an example of a `HealthCheck`, go read the code of the `MaximumAgeInDays` and `MaximumStorageInMegabytes` health checks that are provided by the package.
