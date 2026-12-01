use crate::{BackupCollection, BackupDestination, Config, Result, Storage, backup::Lifecycle};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

/// A failed health rule. Operational disk errors are reported separately as reachability failures.
#[derive(Clone, Debug, thiserror::Error, PartialEq)]
#[non_exhaustive]
pub enum HealthCheckError {
    /// The destination has no archives.
    #[error("There are no backups of this application.")]
    NoBackups,
    /// The newest archive reached the maximum allowed age.
    #[error("The latest backup made on {0} is too old.")]
    TooOld(DateTime<Utc>),
    /// The inventory exceeds its configured storage allowance.
    #[error("The backups use {bytes} bytes, more than the allowed {maximum_megabytes} MB.")]
    StorageExceeded {
        /// Total stored archive bytes.
        bytes: u64,
        /// Configured limit in binary megabytes (1 MiB = 1,048,576 bytes).
        maximum_megabytes: f64,
    },
    /// A failure reported by an application-defined health check.
    #[error("{0}")]
    Custom(String),
}

/// A named health rule evaluated against an immutable inventory.
pub trait HealthCheck: Send + Sync {
    /// Return a typed failure when the inventory does not meet the threshold.
    fn check_health(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        threshold: f64,
    ) -> std::result::Result<(), HealthCheckError>;
}
/// Fails when no backup exists or its age reaches the threshold in fractional days.
#[derive(Debug)]
pub struct MaximumAgeInDays;
impl HealthCheck for MaximumAgeInDays {
    fn check_health(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        days: f64,
    ) -> std::result::Result<(), HealthCheckError> {
        match backups.newest() {
            None => Err(HealthCheckError::NoBackups),
            Some(backup)
                if (now - backup.date).num_milliseconds() as f64 >= days * 86_400_000.0 =>
            {
                Err(HealthCheckError::TooOld(backup.date))
            }
            _ => Ok(()),
        }
    }
}
/// Fails when archive sizes exceed the threshold in binary megabytes.
#[derive(Debug)]
pub struct MaximumStorageInMegabytes;
impl HealthCheck for MaximumStorageInMegabytes {
    fn check_health(
        &self,
        backups: &BackupCollection,
        _now: DateTime<Utc>,
        maximum: f64,
    ) -> std::result::Result<(), HealthCheckError> {
        if backups.size() as f64 > maximum * 1024.0 * 1024.0 {
            Err(HealthCheckError::StorageExceeded {
                bytes: backups.size(),
                maximum_megabytes: maximum,
            })
        } else {
            Ok(())
        }
    }
}
/// Health rules keyed by the names used in configuration.
pub type HealthChecks = BTreeMap<String, Box<dyn HealthCheck>>;
/// Register the built-in age and storage checks.
pub fn default_checks() -> HealthChecks {
    BTreeMap::from([
        (
            "MaximumAgeInDays".into(),
            Box::new(MaximumAgeInDays) as Box<dyn HealthCheck>,
        ),
        (
            "MaximumStorageInMegabytes".into(),
            Box::new(MaximumStorageInMegabytes) as Box<dyn HealthCheck>,
        ),
    ])
}
/// A failed health rule rendered for console output and notifications.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthCheckFailure {
    /// Configured health check name, or `IsReachable` for disk access failures.
    pub check: String,
    /// Human-readable explanation of the failure.
    pub message: String,
}
/// Health and inventory snapshot for a monitored destination.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupDestinationStatus {
    /// Application backup directory.
    pub backup_name: String,
    /// Laravel storage disk name.
    pub disk_name: String,
    /// Whether the disk inventory could be read.
    pub reachable: bool,
    /// Archive metadata at the time of monitoring.
    pub backups: BackupCollection,
    /// Failed checks and disk access errors.
    pub failure_messages: Vec<HealthCheckFailure>,
}
impl BackupDestinationStatus {
    /// Whether the disk is reachable and all configured checks passed.
    pub fn is_healthy(&self) -> bool {
        self.reachable && self.failure_messages.is_empty()
    }
}
/// Inspect monitored destinations without emitting lifecycle events.
pub async fn statuses(
    config: &Config,
    storage: &Storage,
    checks: &HealthChecks,
    now: DateTime<Utc>,
) -> Result<Vec<BackupDestinationStatus>> {
    config.validate()?;
    let mut statuses = Vec::new();
    for monitor in &config.monitor_backups {
        for disk in &monitor.disks {
            let destination = BackupDestination::create(disk, &monitor.name)?;
            let mut status = BackupDestinationStatus {
                backup_name: monitor.name.clone(),
                disk_name: disk.clone(),
                reachable: true,
                backups: BackupCollection::default(),
                failure_messages: Vec::new(),
            };
            match destination
                .backups(
                    storage,
                    config
                        .backup
                        .timezone
                        .parse()
                        .map_err(|_| crate::invalid("invalid timezone"))?,
                )
                .await
            {
                Ok(backups) => {
                    status.backups = backups;
                    for (name, threshold) in &monitor.health_checks {
                        let check = checks.get(name).ok_or_else(|| {
                            crate::invalid(format!("unknown health check `{name}`"))
                        })?;
                        if let Err(error) = check.check_health(&status.backups, now, *threshold) {
                            status.failure_messages.push(HealthCheckFailure {
                                check: name.clone(),
                                message: error.to_string(),
                            });
                        }
                    }
                }
                Err(error) => {
                    status.reachable = false;
                    status.failure_messages.push(HealthCheckFailure {
                        check: "IsReachable".into(),
                        message: error.to_string(),
                    });
                }
            }
            statuses.push(status);
        }
    }
    statuses.sort_by(|a, b| (&a.backup_name, &a.disk_name).cmp(&(&b.backup_name, &b.disk_name)));
    Ok(statuses)
}
/// Inspect destinations and emit healthy or unhealthy lifecycle events for each one.
pub async fn monitor(
    config: &Config,
    storage: &Storage,
    checks: &HealthChecks,
    lifecycle: &dyn Lifecycle,
    now: DateTime<Utc>,
) -> Result<Vec<BackupDestinationStatus>> {
    let statuses = statuses(config, storage, checks, now).await?;
    for status in &statuses {
        lifecycle.event(if status.is_healthy() { "HealthyBackupWasFound" } else { "UnhealthyBackupWasFound" }, json!({"disk_name": status.disk_name, "backup_name": status.backup_name, "failure_messages": status.failure_messages, "backup_summary": status.backups.summary()})).await?;
    }
    Ok(statuses)
}
