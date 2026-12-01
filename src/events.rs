//! Observational lifecycle events dispatched through Laravel. Mutable changes use `Lifecycle`.

use crate::{Result, monitor::HealthCheckFailure};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

/// Dispatched after dumper hooks and before native database execution.
#[derive(Clone, Debug, Deserialize)]
pub struct DumpingDatabase {
    /// Laravel connection name.
    pub connection: String,
    /// Database name selected by the native dumper.
    pub database: String,
}

/// Source paths are ready for archiving, after mutable manifest hooks.
#[derive(Clone, Debug, Deserialize)]
pub struct BackupManifestWasCreated {
    /// Selected files, directories and generated dumps.
    pub files: Vec<PathBuf>,
}

/// Archive creation and mutable ZIP hooks have completed.
#[derive(Clone, Debug, Deserialize)]
pub struct BackupZipWasCreated {
    /// Temporary archive path, valid until the backup job returns.
    pub path: PathBuf,
}

/// A destination accepted the completed archive.
#[derive(Clone, Debug, Deserialize)]
pub struct BackupWasSuccessful {
    /// Laravel disk name.
    pub disk_name: String,
    /// Logical backup directory.
    pub backup_name: String,
    /// Fresh inventory summary, or an `error` field if inventory could not be read.
    pub backup_summary: Value,
}

/// A backup attempt exhausted its retries, or a disk failed with continuation enabled.
#[derive(Clone, Debug, Deserialize)]
pub struct BackupHasFailed {
    /// Failed disk, if the failure was specific to a destination.
    pub disk_name: Option<String>,
    /// Logical backup directory, if known.
    pub backup_name: Option<String>,
    /// Human-readable operation error.
    pub error: String,
}

/// Retention cleanup completed for a destination.
#[derive(Clone, Debug, Deserialize)]
pub struct CleanupWasSuccessful {
    /// Laravel disk name.
    pub disk_name: String,
    /// Logical backup directory.
    pub backup_name: String,
    /// Inventory summary after deletion.
    pub backup_summary: Value,
}

/// Retention cleanup failed for a destination.
#[derive(Clone, Debug, Deserialize)]
pub struct CleanupHasFailed {
    /// Laravel disk name.
    pub disk_name: String,
    /// Logical backup directory.
    pub backup_name: String,
    /// Human-readable cleanup error.
    pub error: String,
}

/// A monitored destination passed all health checks.
#[derive(Clone, Debug, Deserialize)]
pub struct HealthyBackupWasFound {
    /// Laravel disk name.
    pub disk_name: String,
    /// Logical backup directory.
    pub backup_name: String,
    /// Monitored inventory summary.
    pub backup_summary: Value,
}

/// A monitored destination was unreachable or failed a health check.
#[derive(Clone, Debug, Deserialize)]
pub struct UnhealthyBackupWasFound {
    /// Laravel disk name.
    pub disk_name: String,
    /// Logical backup directory.
    pub backup_name: String,
    /// All failing checks, including disk reachability errors.
    pub failure_messages: Vec<HealthCheckFailure>,
    /// Monitored inventory summary.
    pub backup_summary: Value,
}

pub(crate) async fn dispatch(name: &str, payload: Value) -> Result<()> {
    match name {
        "DumpingDatabase" => {
            laravel::event::dispatch(serde_json::from_value::<DumpingDatabase>(payload)?).await?
        }
        "BackupManifestWasCreated" => {
            laravel::event::dispatch(serde_json::from_value::<BackupManifestWasCreated>(payload)?)
                .await?
        }
        "BackupZipWasCreated" => {
            laravel::event::dispatch(serde_json::from_value::<BackupZipWasCreated>(payload)?)
                .await?
        }
        "BackupWasSuccessful" => {
            laravel::event::dispatch(serde_json::from_value::<BackupWasSuccessful>(payload)?)
                .await?
        }
        "BackupHasFailed" => {
            laravel::event::dispatch(serde_json::from_value::<BackupHasFailed>(payload)?).await?
        }
        "CleanupWasSuccessful" => {
            laravel::event::dispatch(serde_json::from_value::<CleanupWasSuccessful>(payload)?)
                .await?
        }
        "CleanupHasFailed" => {
            laravel::event::dispatch(serde_json::from_value::<CleanupHasFailed>(payload)?).await?
        }
        "HealthyBackupWasFound" => {
            laravel::event::dispatch(serde_json::from_value::<HealthyBackupWasFound>(payload)?)
                .await?
        }
        "UnhealthyBackupWasFound" => {
            laravel::event::dispatch(serde_json::from_value::<UnhealthyBackupWasFound>(payload)?)
                .await?
        }
        _ => {}
    }
    Ok(())
}
