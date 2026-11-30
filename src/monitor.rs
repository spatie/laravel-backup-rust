use crate::{BackupCollection, BackupDestination, Config, Result, Storage, backup::Lifecycle};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

pub trait HealthCheck: Send + Sync {
    fn check_health(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        threshold: f64,
    ) -> std::result::Result<(), String>;
}
pub struct MaximumAgeInDays;
impl HealthCheck for MaximumAgeInDays {
    fn check_health(
        &self,
        backups: &BackupCollection,
        now: DateTime<Utc>,
        days: f64,
    ) -> std::result::Result<(), String> {
        match backups.newest() {
            None => Err("There are no backups of this application.".into()),
            Some(backup)
                if (now - backup.date).num_milliseconds() as f64 >= days * 86_400_000.0 =>
            {
                Err(format!(
                    "The latest backup made on {} is too old.",
                    backup.date
                ))
            }
            _ => Ok(()),
        }
    }
}
pub struct MaximumStorageInMegabytes;
impl HealthCheck for MaximumStorageInMegabytes {
    fn check_health(
        &self,
        backups: &BackupCollection,
        _now: DateTime<Utc>,
        maximum: f64,
    ) -> std::result::Result<(), String> {
        if backups.size() as f64 > maximum * 1024.0 * 1024.0 {
            Err(format!(
                "The backups use {} bytes, more than the allowed {} MB.",
                backups.size(),
                maximum
            ))
        } else {
            Ok(())
        }
    }
}
pub type HealthChecks = BTreeMap<String, Box<dyn HealthCheck>>;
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthCheckFailure {
    pub check: String,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupDestinationStatus {
    pub backup_name: String,
    pub disk_name: String,
    pub reachable: bool,
    pub backups: BackupCollection,
    pub failure_messages: Vec<HealthCheckFailure>,
}
impl BackupDestinationStatus {
    pub fn is_healthy(&self) -> bool {
        self.failure_messages.is_empty()
    }
}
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
                        if let Err(message) = check.check_health(&status.backups, now, *threshold) {
                            status.failure_messages.push(HealthCheckFailure {
                                check: name.clone(),
                                message,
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
