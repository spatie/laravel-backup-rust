use crate::{
    BackupJob, Config, Result, RunOptions, Storage,
    backup::Lifecycle,
    cleanup::{self, CleanupStrategy, DefaultStrategy},
    database::DbDumperFactory,
    invalid,
    monitor::{self, HealthChecks},
};
use chrono::{DateTime, Utc};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::{path::PathBuf, time::Duration};

/// Parser for embedding the package's command syntax in a console client.
#[derive(Debug, Parser)]
#[command(name = "backup")]
pub struct Cli {
    /// Backup operation to execute.
    #[command(subcommand)]
    pub command: BackupCommand,
}
/// The four supported backup operations.
#[derive(Debug, Subcommand)]
pub enum BackupCommand {
    /// Create and publish an archive.
    #[command(name = "backup:run")]
    Run {
        /// Archive source and destination overrides.
        #[command(flatten)]
        options: RunOptions,
        /// Retry, notification and isolation options.
        #[command(flatten)]
        common: CommonOptions,
    },
    /// Remove archives outside the retention policy.
    #[command(name = "backup:clean")]
    Clean {
        /// Retry, notification and isolation options.
        #[command(flatten)]
        common: CommonOptions,
    },
    /// Check health and emit notifications.
    #[command(name = "backup:monitor")]
    Monitor {
        /// Notification and isolation options.
        #[command(flatten)]
        common: CommonOptions,
    },
    /// List destination health without notifications.
    #[command(name = "backup:list")]
    List {
        /// Alternate configuration and isolation options.
        #[command(flatten)]
        common: CommonOptions,
    },
}
/// Options shared by all backup console commands.
#[derive(Clone, Debug, Default, clap::Args)]
pub struct CommonOptions {
    /// Load package settings from this JSON file for this command only.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Keep lifecycle events but suppress notification delivery.
    #[arg(long)]
    pub disable_notifications: bool,
    /// Override the configured retry count; must be at least one.
    #[arg(long)]
    pub tries: Option<u32>,
    /// Acquire a Laravel cache lock, returning this exit code if already locked.
    #[arg(long, num_args=0..=1, default_missing_value="0")]
    pub isolated: Option<u8>,
}
impl BackupCommand {
    /// Mutate options shared by all command variants.
    pub fn common_mut(&mut self) -> &mut CommonOptions {
        match self {
            Self::Run { common, .. }
            | Self::Clean { common }
            | Self::Monitor { common }
            | Self::List { common } => common,
        }
    }
    /// Borrow options shared by all command variants.
    pub fn common(&self) -> &CommonOptions {
        match self {
            Self::Run { common, .. }
            | Self::Clean { common }
            | Self::Monitor { common }
            | Self::List { common } => common,
        }
    }
}
/// Application-scoped dependencies used by all four console commands.
pub struct BackupManager {
    /// Default package settings, replaced per command by `--config` when supplied.
    pub config: Config,
    /// Laravel disk resolver.
    pub storage: Storage,
    /// Native database dumper connections and extensions.
    pub dumpers: DbDumperFactory,
    /// Shared lifecycle hooks and notification delivery.
    pub lifecycle: std::sync::Arc<dyn Lifecycle>,
    /// Named health checks used by monitoring configuration.
    pub checks: HealthChecks,
    /// Override the configured default retention strategy.
    pub cleanup_strategy: Option<Box<dyn CleanupStrategy>>,
}
impl std::fmt::Debug for BackupManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupManager")
            .field("config", &self.config)
            .field("storage", &self.storage)
            .field("dumpers", &self.dumpers)
            .field("checks", &self.checks.keys())
            .finish_non_exhaustive()
    }
}
struct QuietNotifications<'a>(&'a dyn Lifecycle);
#[async_trait::async_trait]
impl Lifecycle for QuietNotifications<'_> {
    fn dumping_database(
        &self,
        connection: &str,
        dumper: &mut spatie_db_dumper::DbDumper,
    ) -> Result<()> {
        self.0.dumping_database(connection, dumper)
    }
    fn manifest_was_created(&self, manifest: &mut crate::Manifest) -> Result<()> {
        self.0.manifest_was_created(manifest)
    }
    fn zip_was_created(&self, path: &std::path::Path) -> Result<()> {
        self.0.zip_was_created(path)
    }
    async fn event(&self, name: &str, payload: serde_json::Value) -> Result<()> {
        self.0.event_without_notifications(name, payload).await
    }
}
impl BackupManager {
    /// Resolve named storage disks and database sources from the active Laravel application.
    pub fn from_framework() -> Result<Self> {
        let mut config = laravel::config().section::<Config>().clone();
        config.resolve_framework_defaults();
        let lifecycle = std::sync::Arc::new(crate::notifications::EventHandler::new(
            config.notifications.clone(),
        ));
        let mut manager = Self::new(config, Storage::from_framework());
        manager.dumpers = DbDumperFactory::from_framework()?;
        manager.lifecycle = lifecycle;
        Ok(manager)
    }

    /// Create a manager with built-in health checks and no notification handler or dump sources.
    pub fn new(config: Config, storage: Storage) -> Self {
        Self {
            config,
            storage,
            dumpers: DbDumperFactory::default(),
            lifecycle: std::sync::Arc::new(()),
            checks: monitor::default_checks(),
            cleanup_strategy: None,
        }
    }
    /// Execute a command with retries and optional isolation, returning exit code and JSON output.
    pub async fn execute(
        &self,
        command: &BackupCommand,
        now: DateTime<Utc>,
    ) -> Result<(u8, String)> {
        if let Some(code) = command.common().isolated {
            use laravel::time::ToSpan;
            let lock = laravel::cache::lock("spatie-backup", 24.hours())?;
            return lock
                .get(|| async { Ok(self.execute_unlocked(command, now).await) })
                .await?
                .unwrap_or_else(|| {
                    Ok((code, "Another backup command is already running.\n".into()))
                });
        }
        self.execute_unlocked(command, now).await
    }
    async fn execute_unlocked(
        &self,
        command: &BackupCommand,
        now: DateTime<Utc>,
    ) -> Result<(u8, String)> {
        let common = command.common();
        let mut config = if let Some(path) = &common.config {
            serde_json::from_reader(std::fs::File::open(path)?)?
        } else {
            self.config.clone()
        };
        config.resolve_framework_defaults();
        config.resolve_paths(&laravel::config().app.base_path)?;
        config.validate()?;
        let fallback = DefaultStrategy(config.cleanup.default_strategy.clone());
        let strategy = self.cleanup_strategy.as_deref().unwrap_or(&fallback);
        let configured_lifecycle = self.lifecycle.with_config(&config)?;
        let active_lifecycle = configured_lifecycle
            .as_deref()
            .unwrap_or(self.lifecycle.as_ref());
        let quiet = QuietNotifications(active_lifecycle);
        let lifecycle: &dyn Lifecycle = if common.disable_notifications {
            &quiet
        } else {
            active_lifecycle
        };
        let (tries, delay) = match command {
            BackupCommand::Run { .. } => (config.backup.tries, config.backup.retry_delay),
            BackupCommand::Clean { .. } => (config.cleanup.tries, config.cleanup.retry_delay),
            _ => (1, 0),
        };
        let tries = common.tries.unwrap_or(tries);
        if tries == 0 {
            return Err(invalid("tries must be at least one"));
        }
        for attempt in 0..tries {
            if config.log_enabled {
                tracing::info!(
                    target: "spatie_backup",
                    backup_name = config.backup.name,
                    attempt = attempt + 1,
                    "Starting backup command"
                );
            }
            let result = match command {
                BackupCommand::Run { options, .. } => {
                    let mut options = options.clone();
                    let base_path = laravel::config().app.base_path.clone();
                    for path in &mut options.exclude {
                        *path = base_path
                            .join(&*path)
                            .to_str()
                            .ok_or_else(|| invalid("exclude path must be UTF-8"))?
                            .to_owned();
                    }
                    BackupJob {
                        config: &config,
                        storage: &self.storage,
                        lifecycle,
                        options,
                        dumpers: &self.dumpers,
                    }
                    .run(now)
                    .await
                    .and_then(|report| Ok((0, serde_json::to_string_pretty(&report)?)))
                }
                BackupCommand::Clean { .. } => {
                    cleanup::clean(&config, &self.storage, strategy, lifecycle, now)
                        .await
                        .and_then(|removed| Ok((0, serde_json::to_string_pretty(&removed)?)))
                }
                BackupCommand::Monitor { .. } | BackupCommand::List { .. } => {
                    let statuses = if matches!(command, BackupCommand::Monitor { .. }) {
                        monitor::monitor(&config, &self.storage, &self.checks, lifecycle, now).await
                    } else {
                        monitor::statuses(&config, &self.storage, &self.checks, now).await
                    }?;
                    let code = u8::from(
                        matches!(command, BackupCommand::Monitor { .. })
                            && statuses.iter().any(|status| !status.is_healthy()),
                    );
                    Ok((code, serde_json::to_string_pretty(&statuses)?))
                }
            };
            if config.log_enabled {
                tracing::info!(
                    target: "spatie_backup",
                    backup_name = config.backup.name,
                    success = matches!(&result, Ok((0, _))),
                    "Backup command completed"
                );
            }
            match result {
                Ok(output) => return Ok(output),
                Err(error) if attempt + 1 == tries || matches!(error, crate::Error::Cancelled) => {
                    let (disk_name, backup_name) = match &error {
                        crate::Error::Destination {
                            disk_name,
                            backup_name,
                            ..
                        } => (Some(disk_name), backup_name),
                        _ => (None, &config.backup.name),
                    };
                    if matches!(command, BackupCommand::Run { .. })
                        && let Err(notification) = lifecycle.event(
                            "BackupHasFailed",
                            json!({"disk_name": disk_name, "backup_name": backup_name,"error": error.to_string()}),
                        ).await
                    {
                        return Err(crate::Error::Notification {
                            operation: Box::new(error),
                            notification: Box::new(notification),
                        });
                    }
                    return Err(error);
                }
                Err(_) => tokio::time::sleep(Duration::from_secs(delay)).await,
            }
        }
        unreachable!("nonzero retry count checked above")
    }
}
