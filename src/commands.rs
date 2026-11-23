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
    pub locks: Option<std::sync::Arc<dyn spatie_laravel_contracts::locking::AtomicLocks>>,
    pub reporters:
        std::collections::BTreeMap<String, Box<dyn spatie_laravel_contracts::Reporter + Send>>,
}
struct QuietNotifications<'a>(&'a dyn Lifecycle);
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
    fn event(&self, name: &str, payload: serde_json::Value) -> Result<()> {
        self.0.event_without_notifications(name, payload)
    }
}
impl BackupManager {
    pub fn new(config: Config, storage: Storage) -> Self {
        Self {
            config,
            storage,
            dumpers: DbDumperFactory::default(),
            lifecycle: std::sync::Arc::new(()),
            checks: monitor::default_checks(),
            cleanup_strategy: None,
            locks: None,
            reporters: Default::default(),
        }
    }
    pub fn execute(&mut self, command: &BackupCommand, now: DateTime<Utc>) -> Result<(u8, String)> {
        let common = command.common();
        let config = if let Some(path) = &common.config {
            serde_json::from_reader(std::fs::File::open(path)?)?
        } else {
            self.config.clone()
        };
        config.validate()?;
        let local_locks = spatie_laravel_standin::locking::FileLocks {
            directory: config.backup.temporary_directory.clone(),
        };
        let locks: &dyn spatie_laravel_contracts::locking::AtomicLocks =
            self.locks.as_deref().unwrap_or(&local_locks);
        let _lock = if let Some(code) = common.isolated {
            match locks.acquire("backup")? {
                Some(guard) => Some(guard),
                None => return Ok((code, "Another backup command is already running.\n".into())),
            }
        } else {
            None
        };
        let fallback = DefaultStrategy(config.cleanup.default_strategy.clone());
        let strategy = self.cleanup_strategy.as_deref().unwrap_or(&fallback);
        let configured_lifecycle = self.lifecycle.with_config(&config);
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
        let mut reporter = config
            .log_channel
            .as_ref()
            .map(|name| {
                self.reporters
                    .get_mut(name)
                    .ok_or_else(|| invalid(format!("log channel `{name}` is not registered")))
            })
            .transpose()?;
        for attempt in 0..tries {
            if let Some(reporter) = reporter.as_mut() {
                reporter.report(spatie_laravel_contracts::Report {
                    message: "Starting backup command".into(),
                    context: json!({"backup_name": config.backup.name, "attempt": attempt + 1}),
                })?;
            }
            let result = match command {
                BackupCommand::Run { options, .. } => BackupJob {
                    config: &config,
                    storage: &mut self.storage,
                    lifecycle,
                    options: options.clone(),
                    dumpers: &self.dumpers,
                }
                .run(now)
                .and_then(|report| Ok((0, serde_json::to_string_pretty(&report)?))),
                BackupCommand::Clean { .. } => {
                    cleanup::clean(&config, &mut self.storage, strategy, lifecycle, now)
                        .and_then(|removed| Ok((0, serde_json::to_string_pretty(&removed)?)))
                }
                BackupCommand::Monitor { .. } | BackupCommand::List { .. } => {
                    let statuses = if matches!(command, BackupCommand::Monitor { .. }) {
                        monitor::monitor(&config, &self.storage, &self.checks, lifecycle, now)
                    } else {
                        monitor::statuses(&config, &self.storage, &self.checks, now)
                    }?;
                    let code = u8::from(
                        matches!(command, BackupCommand::Monitor { .. })
                            && statuses.iter().any(|status| !status.is_healthy()),
                    );
                    Ok((code, serde_json::to_string_pretty(&statuses)?))
                }
            };
            if let Some(reporter) = reporter.as_mut() {
                reporter.report(spatie_laravel_contracts::Report {
                    message: match &result { Ok(_) => "Backup command completed".into(), Err(error) => error.to_string() },
                    context: json!({"backup_name": config.backup.name, "attempt": attempt + 1, "success": matches!(&result, Ok((0, _)))}),
                })?;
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
                        )
                    {
                        return Err(crate::Error::Notification {
                            operation: Box::new(error),
                            notification: Box::new(notification),
                        });
                    }
                    return Err(error);
                }
                Err(_) => std::thread::sleep(Duration::from_secs(delay)),
            }
        }
        unreachable!("nonzero retry count checked above")
    }
}
