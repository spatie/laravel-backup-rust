---
title: Cleaning up old backups
weight: 1
---

- Run `backup:clean` through your application's console, or use the bundled binary:

```sh
cargo run -- backup:clean
cargo run -- backup:clean --config=config/backup.json
```

- The default strategy always protects the newest backup, regardless of age or size.
- Retention windows are consecutive, not overlapping. After the all-backups window, it keeps the newest archive in each calendar day, ISO week, month and year in turn.
- The optional storage limit removes the oldest remaining archives until the limit is met, without deleting the newest archive. One oversized newest archive can exceed the limit.
- When the storage limit removes archives that age-based retention would keep, cleanup logs one warning per destination with the count and configured MB limit. Consider increasing `delete_oldest_backups_when_using_more_megabytes_than` if this happens regularly. Age-only deletions and a lone oversized newest archive do not trigger the warning. Set `log_enabled` to `false` to suppress package logs.
- Sizes use binary megabytes (1 MiB = 1,048,576 bytes). Calendar boundaries use `backup.timezone`.

```rust
use spatie_backup::{Config, config::StrategyConfig};

let mut config = Config::default();
config.cleanup.default_strategy = StrategyConfig {
    keep_all_backups_for_days: 7,
    keep_daily_backups_for_days: 16,
    keep_weekly_backups_for_weeks: 8,
    keep_monthly_backups_for_months: 4,
    keep_yearly_backups_for_years: 2,
    delete_oldest_backups_when_using_more_megabytes_than: Some(5000),
};
# config.validate()?;
# assert_eq!(config.cleanup.default_strategy.keep_daily_backups_for_days, 16);
# Ok::<(), spatie_backup::Error>(())
```

## Custom strategies

- Implement `CleanupStrategy` and assign it to `manager.cleanup_strategy` through your [application service binding](../installation-and-setup.md).
- Existing custom strategies need no changes. They can optionally implement `storage_limit_warning` to describe their own successful storage-limit deletions.
- `BackupCollection::new` and JSON deserialization sort inventories newest first. Use `.iter()` to borrow entries; collection contents cannot be reordered in place.
- Return only paths from the supplied inventory. The cleanup job rejects the newest archive and foreign paths before deleting anything on that destination.
- For example, this strategy keeps the three newest archives:

```rust
use chrono::{DateTime, Utc};
use spatie_backup::{BackupCollection, Result, cleanup::CleanupStrategy};

struct KeepThree;

impl CleanupStrategy for KeepThree {
    fn deletions(
        &self,
        backups: &BackupCollection,
        _now: DateTime<Utc>,
        _timezone: chrono_tz::Tz,
    ) -> Result<Vec<String>> {
        Ok(backups.iter().skip(3).map(|backup| backup.path.clone()).collect())
    }
}
# let backups = BackupCollection::new((0..5).map(|index| spatie_backup::Backup {
#     path: format!("app/{index}.zip"),
#     date: "2026-11-23T12:00:00Z".parse().unwrap(),
#     size_in_bytes: 10,
# }));
# assert_eq!(KeepThree.deletions(&backups, Utc::now(), chrono_tz::UTC)?, ["app/1.zip", "app/0.zip"]);
# Ok::<(), spatie_backup::Error>(())
```

## Notifications

- Cleanup dispatches `CleanupWasSuccessful` or `CleanupHasFailed` per destination.
- Configure channels and recipients in the [notification guide](../sending-notifications/overview.md).
- `--disable-notifications` suppresses delivery without suppressing lifecycle events.
