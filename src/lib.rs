#![doc = include_str!("../README.md")]

pub mod backup;
pub mod cleanup;
pub mod commands;
pub mod config;
pub mod database;
pub mod destination;
pub mod events;
pub mod monitor;
pub mod notifications;
pub mod provider;

pub use backup::{BackupJob, BackupReport, FileSelection, Lifecycle, Manifest, RunOptions};
pub use config::Config;
pub use destination::{Backup, BackupCollection, BackupDestination, Storage};
pub use provider::service_provider;

#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../docs/installation-and-setup.md")]
    mod installation {}
    #[doc = include_str!("../docs/taking-backups/overview.md")]
    mod backups {}
    #[doc = include_str!("../docs/taking-backups/events.md")]
    mod backup_events {}
    #[doc = include_str!("../docs/cleaning-up-old-backups/overview.md")]
    mod cleanup {}
    #[doc = include_str!("../docs/cleaning-up-old-backups/events.md")]
    mod cleanup_events {}
    #[doc = include_str!("../docs/monitoring-the-health-of-all-backups/overview.md")]
    mod monitoring {}
    #[doc = include_str!("../docs/monitoring-the-health-of-all-backups/events.md")]
    mod monitor_events {}
    #[doc = include_str!("../docs/monitoring-the-health-of-all-backups/creating-your-custom-health-check.md")]
    mod custom_check {}
    #[doc = include_str!("../docs/advanced-usage/adding-extra-files-to-a-backup.md")]
    mod files {}
    #[doc = include_str!("../docs/advanced-usage/binary-database-dumps-with-postgresql.md")]
    mod postgres {}
    #[doc = include_str!("../docs/sending-notifications/overview.md")]
    mod notifications {}
    #[doc = include_str!("../docs/sending-notifications/adding-extra-notification-channels.md")]
    mod channels {}
    #[doc = include_str!("../docs/sending-notifications/customizing-the-notifiable.md")]
    mod notifiable {}
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("backup cancelled")]
    Cancelled,
    #[error(transparent)]
    Dump(#[from] spatie_db_dumper::Error),
    #[error("invalid configuration: {0}")]
    Invalid(String),
    #[error("backup failed: {0}")]
    Backup(String),
    #[error("backup to disk `{disk_name}` failed: {source}")]
    Destination {
        disk_name: String,
        backup_name: String,
        source: Box<Error>,
    },
    #[error("backup verification failed: {0}")]
    Verification(String),
    #[error("{operation}; notification also failed: {notification}")]
    Notification {
        operation: Box<Error>,
        notification: Box<Error>,
    },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("framework operation failed: {0}")]
    Framework(String),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Framework(error.to_string())
    }
}

pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

pub(crate) fn logical_path(value: &str) -> Result<()> {
    if value.is_empty()
        || value.contains(['\\', ':'])
        || value.chars().any(char::is_control)
        || value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid("expected a non-empty relative logical path"));
    }
    Ok(())
}
