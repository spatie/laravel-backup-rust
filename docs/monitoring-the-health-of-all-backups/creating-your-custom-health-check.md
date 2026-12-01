---
title: Creating your custom health check
weight: 2
---

- Implement `HealthCheck` to inspect a newest-first inventory.
- Return `Ok(())` when healthy, a built-in `HealthCheckError` for standard failures, or `HealthCheckError::Custom` for your own rule.
- The configured threshold is a finite, non-negative number. Give it a clear unit in your check's documentation.
- Register the check in `manager.checks` and add its threshold to each monitored backup.
- Install the customized manager through the application's [service binding](../installation-and-setup.md), so console commands use it.

```rust
use chrono::{DateTime, Utc};
use spatie_backup::{BackupCollection, monitor::{HealthCheck, HealthCheckError}};

/// Require a minimum number of archives on each monitored disk.
struct MinimumCount;

impl HealthCheck for MinimumCount {
    fn check_health(
        &self,
        backups: &BackupCollection,
        _now: DateTime<Utc>,
        minimum: f64,
    ) -> Result<(), HealthCheckError> {
        if (backups.count() as f64) < minimum {
            return Err(HealthCheckError::Custom(format!(
                "Expected at least {minimum} archives, found {}.", backups.count()
            )));
        }
        Ok(())
    }
}
# assert!(matches!(MinimumCount.check_health(&BackupCollection::default(), Utc::now(), 2.0), Err(HealthCheckError::Custom(_))));
# assert!(MinimumCount.check_health(&BackupCollection::default(), Utc::now(), 0.0).is_ok());
# use spatie_backup::{Config, Storage, commands::BackupManager};
# let mut manager = BackupManager::new(Config::default(), Storage::default());

manager.checks.insert("MinimumCount".into(), Box::new(MinimumCount));
manager.config.monitor_backups[0].health_checks.insert("MinimumCount".into(), 2.0);
# assert!(manager.checks["MinimumCount"].check_health(&BackupCollection::default(), Utc::now(), 2.0).is_err());
```
