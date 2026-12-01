use crate::{
    BackupDestination, Config, Error, Result, Storage, files::absolute, invalid, logical_path,
};
pub use crate::{archive::verify_archive, files::FileSelection};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Mutable lifecycle hooks supplement the framework's observational event bus.
#[async_trait::async_trait]
pub trait Lifecycle: Send + Sync {
    /// Scope a lifecycle handler to command-specific configuration, or reuse it with `None`.
    fn with_config(&self, _config: &Config) -> Result<Option<std::sync::Arc<dyn Lifecycle>>> {
        Ok(None)
    }
    /// Dispatch an observational event and its notifications.
    async fn event(&self, _name: &str, _payload: Value) -> Result<()> {
        Ok(())
    }
    /// Dispatch an event while suppressing delivery in notification-aware handlers.
    async fn event_without_notifications(&self, name: &str, payload: Value) -> Result<()> {
        self.event(name, payload).await
    }
    /// Change a native dumper before its command is executed.
    fn dumping_database(
        &self,
        _connection: &str,
        _dumper: &mut spatie_db_dumper::DbDumper,
    ) -> Result<()> {
        Ok(())
    }
    /// Add or remove paths before archive creation.
    fn manifest_was_created(&self, _manifest: &mut Manifest) -> Result<()> {
        Ok(())
    }
    /// Inspect or modify a completed archive before verification and publication.
    fn zip_was_created(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
}
#[async_trait::async_trait]
impl Lifecycle for () {}

/// Source paths gathered for one archive, including generated database dumps.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    /// Files and directories to include in the archive.
    pub files: Vec<PathBuf>,
}
impl Manifest {
    /// Append source paths from an application lifecycle hook.
    pub fn add_files(&mut self, files: impl IntoIterator<Item = PathBuf>) -> &mut Self {
        self.files.extend(files);
        self
    }
    /// Number of source paths, before duplicate archive-name validation.
    pub fn count(&self) -> usize {
        self.files.len()
    }
}
/// Per-run overrides, also exposed as `backup:run` console options.
#[derive(Clone, Debug, Default, clap::Args)]
pub struct RunOptions {
    /// Back up databases without application files.
    #[arg(long, conflicts_with = "only_files")]
    pub only_db: bool,
    /// Back up application files without database dumps.
    #[arg(long)]
    pub only_files: bool,
    /// Restrict dumps to these configured connection names; empty selects all.
    #[arg(long)]
    pub db_name: Vec<String>,
    /// Restrict publication to one configured destination disk.
    #[arg(long)]
    pub only_to_disk: Option<String>,
    /// Override the timestamped ZIP filename with a basename ending in `.zip`.
    #[arg(long)]
    pub filename: Option<String>,
    /// Append a suffix before the ZIP extension.
    #[arg(long)]
    pub filename_suffix: Option<String>,
    /// Additional source exclusions resolved against the application's base path by commands.
    #[arg(long)]
    pub exclude: Vec<String>,
    /// Override the logical destination directory.
    #[arg(long)]
    pub destination_path: Option<String>,
    /// Maximum runtime in seconds, checked between files and during dump execution.
    #[arg(long)]
    pub timeout: Option<u64>,
    /// Optional cancellation flag, checked between files and publication steps.
    #[arg(skip)]
    pub cancelled: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}
/// Outcome of a run that reached at least one destination.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupReport {
    /// Published ZIP basename.
    pub filename: String,
    /// Number of archive entries, including directories.
    pub file_count: usize,
    /// Archive size in bytes.
    pub size: u64,
    /// Disk names that accepted the archive.
    pub successful_disks: Vec<String>,
    /// Disk names and error messages when continuing after destination failures.
    pub failures: Vec<(String, String)>,
}
/// Creates an archive and streams it to configured Laravel disks.
pub struct BackupJob<'a> {
    /// Validated at the beginning of each run.
    pub config: &'a Config,
    /// Disk resolver and automatic source exclusions.
    pub storage: &'a Storage,
    /// Mutable hooks, events and notifications for this run.
    pub lifecycle: &'a dyn Lifecycle,
    /// Command-specific overrides.
    pub options: RunOptions,
    /// Database connections and native dumper extensions.
    pub dumpers: &'a crate::database::DbDumperFactory,
}
impl std::fmt::Debug for BackupJob<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupJob")
            .field("config", &self.config)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}
impl BackupJob<'_> {
    /// Run once at the supplied timestamp. Temporary files are removed on return.
    pub fn run(
        &self,
        now: DateTime<Utc>,
    ) -> futures_util::future::BoxFuture<'_, Result<BackupReport>> {
        // Keep archive state out of callers' futures on Windows' 1 MiB main stack.
        Box::pin(async move {
            self.config.validate()?;
            if self.options.only_db && self.options.only_files {
                return Err(invalid("cannot use only-db and only-files together"));
            }
            let started = Instant::now();
            let timeout = self.options.timeout.map(Duration::from_secs);
            let check_timeout = || -> Result<()> {
                if self
                    .options
                    .cancelled
                    .as_ref()
                    .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
                {
                    Err(Error::Cancelled)
                } else if timeout.is_some_and(|duration| started.elapsed() >= duration) {
                    Err(Error::Timeout)
                } else {
                    Ok(())
                }
            };
            check_timeout()?;
            let disks: Vec<_> = self
                .config
                .backup
                .destination
                .disks
                .iter()
                .filter(|disk| {
                    self.options
                        .only_to_disk
                        .as_ref()
                        .is_none_or(|selected| selected == *disk)
                })
                .cloned()
                .collect();
            if disks.is_empty() {
                return Err(invalid("no backup destinations selected"));
            }
            fs::create_dir_all(&self.config.backup.temporary_directory)?;
            let temporary = tempfile::Builder::new()
                .prefix("backup-")
                .tempdir_in(&self.config.backup.temporary_directory)?;
            let timezone: chrono_tz::Tz = self
                .config
                .backup
                .timezone
                .parse()
                .map_err(|_| invalid("invalid timezone"))?;
            let mut filename = self.options.filename.clone().unwrap_or_else(|| {
                now.with_timezone(&timezone)
                    .format("%Y-%m-%d-%H-%M-%S.zip")
                    .to_string()
            });
            if let Some(suffix) = &self.options.filename_suffix {
                let path = Path::new(&filename);
                filename = format!(
                    "{}-{suffix}.{}",
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default(),
                    path.extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                );
            }
            filename = format!(
                "{}{filename}",
                self.config.backup.destination.filename_prefix
            );
            logical_path(&filename)?;
            if filename.contains('/') || !filename.ends_with(".zip") {
                return Err(invalid("archive filename must be a .zip basename"));
            }
            let backup_name = self
                .options
                .destination_path
                .as_deref()
                .unwrap_or(&self.config.backup.name);
            logical_path(backup_name)?;
            let mut manifest = Manifest::default();
            if !self.options.only_files {
                manifest.add_files(
                    self.dumpers
                        .dump(
                            &self.config.backup,
                            &self.options.db_name,
                            temporary.path(),
                            now,
                            timeout,
                            self.lifecycle,
                        )
                        .await?,
                );
            }
            if !self.options.only_db {
                let mut selection = FileSelection {
                    config: self.config.backup.source.files.clone(),
                };
                selection.exclude_files_from(self.options.exclude.clone());
                let mut excluded = vec![absolute(&self.config.backup.temporary_directory)?];
                excluded.extend(
                    self.storage
                        .local_roots()
                        .iter()
                        .map(|root| root.join(backup_name)),
                );
                manifest.add_files(selection.selected_files(&excluded)?);
            }
            self.lifecycle.manifest_was_created(&mut manifest)?;
            self.lifecycle
                .event("BackupManifestWasCreated", json!({"files": manifest.files}))
                .await?;
            if manifest.files.is_empty() {
                return Err(invalid("there are no files to be backed up"));
            }
            check_timeout()?;
            let path = temporary.path().join(&filename);
            let file_count = crate::archive::create(
                &self.config.backup,
                &manifest,
                temporary.path(),
                &path,
                check_timeout,
            )?;
            self.lifecycle.zip_was_created(&path)?;
            self.lifecycle
                .event("BackupZipWasCreated", json!({"path": path}))
                .await?;
            if self.config.backup.verify_backup {
                verify_archive(&path, file_count, self.config.backup.password.as_deref())?;
            }
            let mut report = BackupReport {
                filename,
                file_count,
                size: fs::metadata(&path)?.len(),
                successful_disks: Vec::new(),
                failures: Vec::new(),
            };
            for disk in disks {
                check_timeout()?;
                let destination = BackupDestination::create(&disk, backup_name)?;
                match destination.write(self.storage, &path).await {
                    Ok(()) => {
                        check_timeout()?;
                        self.lifecycle.event(
                        "BackupWasSuccessful",
                        json!({"disk_name": disk, "backup_name": backup_name, "backup_summary": destination.summary(self.storage, timezone).await}),
                    ).await?;
                        report.successful_disks.push(disk);
                    }
                    Err(error) => {
                        if !self.config.backup.destination.continue_on_failure {
                            return Err(Error::Destination {
                                disk_name: disk,
                                backup_name: backup_name.into(),
                                source: Box::new(error),
                            });
                        }
                        self.lifecycle.event("BackupHasFailed", json!({"disk_name": disk, "backup_name": backup_name, "error": error.to_string(), "backup_summary": destination.summary(self.storage, timezone).await})).await?;
                        report.failures.push((disk, error.to_string()));
                    }
                }
            }
            if report.successful_disks.is_empty() {
                return Err(Error::NoSuccessfulDestination);
            }
            Ok(report)
        })
    }
}
