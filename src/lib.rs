#![doc = include_str!("../README.md")]

mod archive;
mod error;
mod files;

/// Archive jobs, manifests and mutable lifecycle hooks.
pub mod backup;
/// Retention strategies and cleanup jobs.
pub mod cleanup;
/// Programmatic console command execution and application services.
pub mod commands;
/// Serializable backup, retention and monitoring configuration.
pub mod config;
/// Native database dump configuration and execution.
pub mod database;
/// Backup inventories on Laravel storage disks.
pub mod destination;
pub mod events;
/// Backup health checks and monitoring results.
pub mod monitor;
/// Laravel notification content, recipients and channels.
pub mod notifications;
/// Laravel service-provider registration.
pub mod provider;

pub use backup::{BackupJob, BackupReport, FileSelection, Lifecycle, Manifest, RunOptions};
pub use config::Config;
pub use destination::{Backup, BackupCollection, BackupDestination, Storage};
pub use error::{Error, Result};
pub use provider::service_provider;

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/guide_doctests.rs"));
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
