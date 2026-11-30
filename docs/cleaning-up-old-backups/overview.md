---
title: Cleaning up old backups
weight: 1
---

Over time the number of backups and the storage required to store them will grow. At some point you will want to clean up old backups.

You can clean up your backups by running:

```bash
cargo run -- backup:clean
```

If you want to clean up backups using a specific configuration, run:

```bash
cargo run -- backup:clean --config=config/backup.json
```

We'll tell you right off the bat that the package by default will never delete the latest backup regardless of its size or age.

## Determining which backups should be deleted

This portion of the configuration determines which backups should be deleted.

```rust
# use spatie_backup::{Config, config::StrategyConfig};
# let mut config = Config::default();
config.cleanup.default_strategy = StrategyConfig {
    // The number of days that all backups must be kept.
    keep_all_backups_for_days: 7,
    // The number of days that all daily backups must be kept.
    keep_daily_backups_for_days: 16,
    // The number of weeks of which one weekly backup must be kept.
    keep_weekly_backups_for_weeks: 8,
    // The number of months of which one monthly backup must be kept.
    keep_monthly_backups_for_months: 4,
    // The number of years of which one yearly backup must be kept.
    keep_yearly_backups_for_years: 2,
    // After cleaning up the backups remove the oldest backup until
    // this amount of megabytes has been reached. Set None for unlimited size.
    delete_oldest_backups_when_using_more_megabytes_than: Some(5000),
};
# config.validate()?;
# assert_eq!(config.cleanup.default_strategy.keep_daily_backups_for_days, 16);
# Ok::<(), Box<dyn std::error::Error>>(())
```

This package provides an opinionated method to determine which old backups should be deleted. We call this the `DefaultStrategy`. This is how it works:

- Rule #1: it will never delete the latest backup regardless of its size or age
- Rule #2: it will keep all backups for the number of days specified in `keep_all_backups_for_days`
- Rule #3: it will only keep daily backups for the number of days specified in `keep_daily_backups_for_days` for all backups older than those covered by rule #2
- Rule #4: it will only keep weekly backups for `keep_weekly_backups_for_weeks`, then monthly backups for `keep_monthly_backups_for_months`, for backups older than those covered by rule #3
- Rule #5: it'll only keep yearly backups for the number of years specified in `keep_yearly_backups_for_years` for all backups older than those covered by rule #4
- Rule #6: it will start deleting old backups until the volume of storage used is lower than the amount specified in `delete_oldest_backups_when_using_more_megabytes_than`.

Of course the numbers used in the default configuration can be adjusted to suit your own needs.

## Creating your own strategy

If your requirements are not covered by the `DefaultStrategy`, you can create your own custom strategy.

Implement the `CleanupStrategy` trait. You only need to implement this method:

```rust
use spatie_backup::BackupCollection;
# use spatie_backup::{Result, cleanup::CleanupStrategy};
# use chrono::{DateTime, Utc};
# struct YourStrategy;
# impl CleanupStrategy for YourStrategy {
fn deletions(&self, backup_collection: &BackupCollection, now: DateTime<Utc>, timezone: chrono_tz::Tz) -> Result<Vec<String>> {
    // ...
#     let _ = (backup_collection, now, timezone);
#     Ok(Vec::new())
}
# }
# assert!(YourStrategy.deletions(&BackupCollection::default(), Utc::now(), chrono_tz::UTC)?.is_empty());
# Ok::<(), Box<dyn std::error::Error>>(())
```

The `BackupCollection` contains `Backup` objects sorted by age. The latest backup is the first one in the collection. Return the paths you want to delete. The cleanup job rejects paths outside this collection and always protects the latest backup.

Using the collection, you can easily manually delete the oldest backup:

```rust
# use spatie_backup::{BackupCollection, Backup};
# use laravel::config::filesystems::LocalDisk;
# let app = laravel::Application::configure().replace_env(laravel::config::Env::default()).create();
# let runtime = tokio::runtime::Runtime::new()?;
# runtime.block_on(app.scope(async || -> spatie_backup::Result<()> {
# let root = tempfile::tempdir()?;
# let disk = laravel::storage::build(LocalDisk::new(root.path()))?;
# disk.put("app/old.zip", "old backup").await?;
# let backups = BackupCollection(vec![Backup { path: "app/old.zip".into(), date: chrono::Utc::now(), size_in_bytes: 10 }]);
// Retrieve an instance of Backup.
let backup = backups.oldest().expect("the inventory is not empty");

// Bye bye backup
backup.delete(&disk).await?;
# assert!(!root.path().join("app/old.zip").exists());
# Ok(())
# }))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Don't forget to assign your custom strategy to `manager.cleanup_strategy`.

## Get notifications when a cleanup goes wrong

You can receive a notification when a cleanup goes wrong. Read the section on [notifications](../sending-notifications/overview.md) for more info.
