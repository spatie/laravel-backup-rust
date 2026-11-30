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

#[derive(Parser)]
#[command(name = "backup")]
pub struct Cli {
    #[command(subcommand)]
    pub command: BackupCommand,
}
#[derive(Subcommand)]
pub enum BackupCommand {
    #[command(name = "backup:run")]
    Run {
        #[command(flatten)]
        options: RunOptions,
        #[command(flatten)]
        common: CommonOptions,
    },
    #[command(name = "backup:clean")]
    Clean {
        #[command(flatten)]
        common: CommonOptions,
    },
    #[command(name = "backup:monitor")]
    Monitor {
        #[command(flatten)]
        common: CommonOptions,
    },
    #[command(name = "backup:list")]
    List {
        #[command(flatten)]
        common: CommonOptions,
    },
}
#[derive(Clone, Default, clap::Args)]
pub struct CommonOptions {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub disable_notifications: bool,
    #[arg(long)]
    pub tries: Option<u32>,
    #[arg(long, num_args=0..=1, default_missing_value="0")]
    pub isolated: Option<u8>,
}
impl BackupCommand {
    pub fn common_mut(&mut self) -> &mut CommonOptions {
        match self {
            Self::Run { common, .. }
            | Self::Clean { common }
            | Self::Monitor { common }
            | Self::List { common } => common,
        }
    }
    pub fn common(&self) -> &CommonOptions {
        match self {
            Self::Run { common, .. }
            | Self::Clean { common }
            | Self::Monitor { common }
            | Self::List { common } => common,
        }
    }
}
pub struct BackupManager {
    pub config: Config,
    pub storage: Storage,
    pub dumpers: DbDumperFactory,
    pub lifecycle: std::sync::Arc<dyn Lifecycle>,
    pub checks: HealthChecks,
    pub cleanup_strategy: Option<Box<dyn CleanupStrategy>>,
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
        let config = laravel::config().section::<Config>().clone();
        let mut manager = Self::new(config.clone(), Storage::from_framework());
        manager.dumpers = DbDumperFactory::from_framework()?;
        manager.lifecycle = std::sync::Arc::new(crate::notifications::EventHandler::new(
            config.notifications,
        ));
        Ok(manager)
    }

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
    pub async fn execute(
        &mut self,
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
        &mut self,
        command: &BackupCommand,
        now: DateTime<Utc>,
    ) -> Result<(u8, String)> {
        let common = command.common();
        let mut config = if let Some(path) = &common.config {
            serde_json::from_reader(std::fs::File::open(path)?)?
        } else {
            self.config.clone()
        };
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
                        storage: &mut self.storage,
                        lifecycle,
                        options,
                        dumpers: &self.dumpers,
                    }
                    .run(now)
                    .await
                    .and_then(|report| Ok((0, serde_json::to_string_pretty(&report)?)))
                }
                BackupCommand::Clean { .. } => {
                    cleanup::clean(&config, &mut self.storage, strategy, lifecycle, now)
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
