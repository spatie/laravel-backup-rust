use crate::{
    BackupCollection, BackupDestination, Config, Result, Storage, backup::Lifecycle,
    config::StrategyConfig, invalid,
};
use chrono::{DateTime, Datelike, Days, Months, Utc};
use serde_json::json;
use std::collections::HashSet;

/// Selects archives to delete from a newest-first inventory.
pub trait CleanupStrategy: Send + Sync {
    /// Return only paths from this inventory. The job always protects the newest backup.
    fn deletions(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        timezone: chrono_tz::Tz,
    ) -> Result<Vec<String>>;

    /// Describe successful storage-limit deletions, if this strategy enforces a limit.
    /// Custom strategies emit no warning by default.
    fn storage_limit_warning(
        &self,
        _backups: &BackupCollection,
        _removed: &[String],
        _now: DateTime<Utc>,
        _timezone: chrono_tz::Tz,
    ) -> Result<Option<String>> {
        Ok(None)
    }
}
/// Calendar-based retention followed by an optional storage limit.
#[derive(Debug, Default)]
pub struct DefaultStrategy(
    /// Retention windows and storage limit.
    pub StrategyConfig,
);
impl CleanupStrategy for DefaultStrategy {
    fn deletions(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        timezone: chrono_tz::Tz,
    ) -> Result<Vec<String>> {
        let cfg = &self.0;
        let now = now.with_timezone(&timezone);
        let all = now
            .checked_sub_days(Days::new(cfg.keep_all_backups_for_days.into()))
            .ok_or_else(|| invalid("retention date overflow"))?;
        let daily = all
            .checked_sub_days(Days::new(cfg.keep_daily_backups_for_days.into()))
            .ok_or_else(|| invalid("retention date overflow"))?;
        let weekly = daily
            .checked_sub_days(Days::new(u64::from(cfg.keep_weekly_backups_for_weeks) * 7))
            .ok_or_else(|| invalid("retention date overflow"))?;
        let monthly = weekly
            .checked_sub_months(Months::new(cfg.keep_monthly_backups_for_months))
            .ok_or_else(|| invalid("retention date overflow"))?;
        let yearly = monthly
            .checked_sub_months(Months::new(
                cfg.keep_yearly_backups_for_years
                    .checked_mul(12)
                    .ok_or_else(|| invalid("retention overflow"))?,
            ))
            .ok_or_else(|| invalid("retention date overflow"))?;
        let mut groups = HashSet::new();
        let mut deletions = HashSet::new();
        for backup in backups.iter() {
            let date = backup.date.with_timezone(&timezone);
            if date > all {
                continue;
            }
            let key = if date >= daily {
                format!("d:{}", date.format("%Y%m%d"))
            } else if date >= weekly {
                format!("w:{}:{}", date.iso_week().year(), date.iso_week().week())
            } else if date >= monthly {
                format!("m:{}", date.format("%Y%m"))
            } else if date >= yearly {
                format!("y:{}", date.year())
            } else {
                deletions.insert(backup.path.clone());
                continue;
            };
            if !groups.insert(key) {
                deletions.insert(backup.path.clone());
            }
        }
        if let Some(newest) = backups.newest() {
            deletions.remove(&newest.path);
        }
        if let Some(maximum) = cfg.delete_oldest_backups_when_using_more_megabytes_than {
            let max = maximum
                .checked_mul(1024 * 1024)
                .ok_or_else(|| invalid("storage limit overflow"))?;
            let mut size: u64 = backups
                .iter()
                .filter(|b| !deletions.contains(&b.path))
                .map(|b| b.size_in_bytes)
                .sum();
            for backup in backups.iter().skip(1).rev() {
                if size <= max {
                    break;
                }
                if deletions.insert(backup.path.clone()) {
                    size = size.saturating_sub(backup.size_in_bytes);
                }
            }
        }
        Ok(backups
            .iter()
            .filter(|b| deletions.contains(&b.path))
            .map(|b| b.path.clone())
            .collect())
    }

    fn storage_limit_warning(
        &self,
        backups: &BackupCollection,
        removed: &[String],
        now: DateTime<Utc>,
        timezone: chrono_tz::Tz,
    ) -> Result<Option<String>> {
        let Some(maximum) = self.0.delete_oldest_backups_when_using_more_megabytes_than else {
            return Ok(None);
        };
        let age_only = Self(StrategyConfig {
            delete_oldest_backups_when_using_more_megabytes_than: None,
            ..self.0.clone()
        })
        .deletions(backups, now, timezone)?
        .into_iter()
        .collect::<HashSet<_>>();
        let count = removed
            .iter()
            .filter(|path| !age_only.contains(*path))
            .count();
        if count == 0 {
            return Ok(None);
        }
        let noun = if count == 1 { "backup" } else { "backups" };
        Ok(Some(format!(
            "Deleted {count} {noun} because the storage limit of {maximum} MB was exceeded. Consider increasing delete_oldest_backups_when_using_more_megabytes_than."
        )))
    }
}
/// Delete selected archives, protecting the newest backup and rejecting foreign paths.
pub async fn clean(
    config: &Config,
    storage: &Storage,
    strategy: &dyn CleanupStrategy,
    lifecycle: &dyn Lifecycle,
    now: DateTime<Utc>,
) -> Result<Vec<String>> {
    config.validate()?;
    let timezone = config
        .backup
        .timezone
        .parse()
        .map_err(|_| invalid("invalid timezone"))?;
    let mut removed = Vec::new();
    for disk in &config.backup.destination.disks {
        let destination = BackupDestination::create(disk, &config.backup.name)?;
        let result = async {
            let backups = destination.backups(storage, timezone).await?;
            let inventory: HashSet<_> = backups.iter().skip(1).map(|b| &b.path).collect();
            let deletions = strategy.deletions(&backups, now, timezone)?;
            if deletions.iter().any(|path| !inventory.contains(path)) {
                return Err(invalid(
                    "cleanup strategy selected a foreign or newest backup",
                ));
            }
            let start = removed.len();
            for path in deletions {
                storage.disk(disk)?.delete(&path).await?;
                removed.push(path);
            }
            if config.log_enabled
                && let Some(warning) =
                    strategy.storage_limit_warning(&backups, &removed[start..], now, timezone)?
            {
                tracing::warn!(
                    target: "spatie_backup",
                    disk_name = disk,
                    backup_name = config.backup.name,
                    "{warning}"
                );
            }
            Ok(())
        }
        .await;
        let event = if result.is_ok() {
            "CleanupWasSuccessful"
        } else {
            "CleanupHasFailed"
        };
        let notification = lifecycle.event(event, json!({"disk_name": disk, "backup_name": config.backup.name, "error": result.as_ref().err().map(ToString::to_string), "backup_summary": destination.summary(storage, timezone).await})).await;
        match (result, notification) {
            (Err(operation), Err(notification)) => {
                return Err(crate::Error::Notification {
                    operation: Box::new(operation),
                    notification: Box::new(notification),
                });
            }
            (Err(error), _) | (_, Err(error)) => return Err(error),
            _ => {}
        }
    }
    Ok(removed)
}
