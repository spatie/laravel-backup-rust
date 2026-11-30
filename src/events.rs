//! Observational lifecycle events dispatched through Laravel. Mutable changes use `Lifecycle`.

use crate::{Result, monitor::HealthCheckFailure};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize)]
pub struct DumpingDatabase {
    pub connection: String,
    pub database: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackupManifestWasCreated {
    pub files: Vec<PathBuf>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackupZipWasCreated {
    pub path: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackupWasSuccessful {
    pub disk_name: String,
    pub backup_name: String,
    pub backup_summary: Value,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackupHasFailed {
    pub disk_name: Option<String>,
    pub backup_name: Option<String>,
    pub error: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CleanupWasSuccessful {
    pub disk_name: String,
    pub backup_name: String,
    pub backup_summary: Value,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CleanupHasFailed {
    pub disk_name: String,
    pub backup_name: String,
    pub error: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HealthyBackupWasFound {
    pub disk_name: String,
    pub backup_name: String,
    pub backup_summary: Value,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UnhealthyBackupWasFound {
    pub disk_name: String,
    pub backup_name: String,
    pub failure_messages: Vec<HealthCheckFailure>,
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
