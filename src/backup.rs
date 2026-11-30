use crate::{
    BackupDestination, Config, Error, Result, Storage,
    config::{Compression, Encryption},
    invalid, logical_path,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Mutable lifecycle hooks supplement the framework's observational event bus.
#[async_trait::async_trait]
pub trait Lifecycle: Send + Sync {
    fn with_config(&self, _config: &Config) -> Result<Option<std::sync::Arc<dyn Lifecycle>>> {
        Ok(None)
    }
    async fn event(&self, _name: &str, _payload: Value) -> Result<()> {
        Ok(())
    }
    async fn event_without_notifications(&self, name: &str, payload: Value) -> Result<()> {
        self.event(name, payload).await
    }
    fn dumping_database(
        &self,
        _connection: &str,
        _dumper: &mut spatie_db_dumper::DbDumper,
    ) -> Result<()> {
        Ok(())
    }
    fn manifest_was_created(&self, _manifest: &mut Manifest) -> Result<()> {
        Ok(())
    }
    fn zip_was_created(&self, _path: &Path) -> Result<()> {
        Ok(())
    }
}
#[async_trait::async_trait]
impl Lifecycle for () {}

#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub files: Vec<PathBuf>,
}
impl Manifest {
    pub fn add_files(&mut self, files: impl IntoIterator<Item = PathBuf>) -> &mut Self {
        self.files.extend(files);
        self
    }
    pub fn count(&self) -> usize {
        self.files.len()
    }
}
#[derive(Clone, Debug, Default)]
pub struct FileSelection {
    pub config: crate::config::SourceFilesConfig,
}
impl FileSelection {
    pub fn create(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            config: crate::config::SourceFilesConfig {
                include: paths.into_iter().collect(),
                exclude: Vec::new(),
                ..Default::default()
            },
        }
    }
    pub fn exclude_files_from(&mut self, paths: impl IntoIterator<Item = String>) -> &mut Self {
        self.config.exclude.extend(paths);
        self
    }
    pub fn should_follow_links(&mut self, follow: bool) -> &mut Self {
        self.config.follow_links = follow;
        self
    }
    pub fn should_ignore_unreadable_dirs(&mut self, ignore: bool) -> &mut Self {
        self.config.ignore_unreadable_directories = ignore;
        self
    }
    pub fn selected_files(&self, automatic_exclusions: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let mut exclusions = automatic_exclusions
            .iter()
            .map(|p| absolute(p))
            .collect::<Result<Vec<_>>>()?;
        for pattern in &self.config.exclude {
            for path in matching_paths(pattern)? {
                exclusions.push(absolute(&path)?);
            }
        }
        let mut selected = Vec::new();
        let mut seen = HashSet::new();
        let mut includes = Vec::new();
        for pattern in &self.config.include {
            let matches = matching_paths(
                pattern
                    .to_str()
                    .ok_or_else(|| invalid("include path must be UTF-8"))?,
            )?;
            if matches.is_empty() {
                return Err(invalid(format!(
                    "include path does not exist: {}",
                    pattern.display()
                )));
            }
            includes.extend(matches);
        }
        for include in includes {
            let include = absolute(&include)?;
            let walker = walkdir::WalkDir::new(&include)
                .min_depth(usize::from(include.is_dir()))
                .follow_links(self.config.follow_links)
                .into_iter()
                .filter_entry(|entry| {
                    let resolved = fs::canonicalize(entry.path())
                        .unwrap_or_else(|_| entry.path().to_path_buf());
                    !exclusions
                        .iter()
                        .any(|excluded| resolved.starts_with(excluded))
                });
            for entry in walker {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error)
                        if self.config.ignore_unreadable_directories
                            && error.io_error().is_some_and(|e| {
                                e.kind() == std::io::ErrorKind::PermissionDenied
                            }) =>
                    {
                        continue;
                    }
                    Err(error) => return Err(Error::Backup(error.to_string())),
                };
                if entry.file_type().is_symlink() {
                    continue;
                }
                let resolved = fs::canonicalize(entry.path())?;
                if seen.insert(resolved) {
                    selected.push(absolute(entry.path())?);
                }
            }
        }
        Ok(selected)
    }
}
fn matching_paths(pattern: &str) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for path in glob::glob_with(
        pattern,
        glob::MatchOptions {
            require_literal_leading_dot: false,
            ..Default::default()
        },
    )
    .map_err(|e| invalid(e.to_string()))?
    {
        let path = path.map_err(|e| invalid(e.to_string()))?;
        if pattern.contains(['*', '?', '['])
            && matches!(
                path.to_string_lossy().rsplit(['/', '\\']).next(),
                Some("." | "..")
            )
        {
            continue;
        }
        paths.push(path);
    }
    Ok(paths)
}
fn absolute(path: &Path) -> Result<PathBuf> {
    if path.exists() {
        return Ok(fs::canonicalize(path)?);
    }
    let path = std::path::absolute(path)?;
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                clean.pop();
            }
            std::path::Component::CurDir => {}
            part => clean.push(part.as_os_str()),
        }
    }
    Ok(clean)
}
#[derive(Clone, Debug, Default, clap::Args)]
pub struct RunOptions {
    #[arg(long, conflicts_with = "only_files")]
    pub only_db: bool,
    #[arg(long)]
    pub only_files: bool,
    #[arg(long)]
    pub db_name: Vec<String>,
    #[arg(long)]
    pub only_to_disk: Option<String>,
    #[arg(long)]
    pub filename: Option<String>,
    #[arg(long)]
    pub filename_suffix: Option<String>,
    #[arg(long)]
    pub exclude: Vec<String>,
    #[arg(long)]
    pub destination_path: Option<String>,
    #[arg(long)]
    pub timeout: Option<u64>,
    #[arg(skip)]
    pub cancelled: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupReport {
    pub filename: String,
    pub file_count: usize,
    pub size: u64,
    pub successful_disks: Vec<String>,
    pub failures: Vec<(String, String)>,
}
pub struct BackupJob<'a> {
    pub config: &'a Config,
    pub storage: &'a mut Storage,
    pub lifecycle: &'a dyn Lifecycle,
    pub options: RunOptions,
    pub dumpers: &'a crate::database::DbDumperFactory,
}
impl BackupJob<'_> {
    pub fn run(
        &mut self,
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
                    Err(Error::Backup("backup timeout exceeded".into()))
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
            let mut zip = ZipWriter::new(File::create(&path)?);
            let cfg = &self.config.backup.destination;
            let method = match cfg.compression_method {
                Compression::Store => CompressionMethod::Stored,
                Compression::Deflate => CompressionMethod::Deflated,
                Compression::Bzip2 => CompressionMethod::Bzip2,
                Compression::Xz => CompressionMethod::Xz,
            };
            let level = match cfg.compression_method {
                Compression::Store => None,
                Compression::Bzip2 | Compression::Xz if cfg.compression_level == 0 => Some(9),
                _ => Some(cfg.compression_level),
            };
            let mut options = SimpleFileOptions::default()
                .compression_method(method)
                .compression_level(level)
                .large_file(true);
            if let Some(password) = self
                .config
                .backup
                .password
                .as_ref()
                .filter(|p| !p.is_empty())
            {
                let mode = match self.config.backup.encryption {
                    Encryption::None => None,
                    Encryption::Aes128 => Some(AesMode::Aes128),
                    Encryption::Aes192 => Some(AesMode::Aes192),
                    Encryption::Default | Encryption::Aes256 => Some(AesMode::Aes256),
                };
                if let Some(mode) = mode {
                    options = options.with_aes_encryption(mode, password);
                }
            }
            let relative = self
                .config
                .backup
                .source
                .files
                .relative_path
                .as_deref()
                .map(absolute)
                .transpose()?;
            let temporary_path = absolute(temporary.path())?;
            let mut names = HashSet::new();
            for file in &manifest.files {
                check_timeout()?;
                let file = absolute(file)?;
                let logical = file
                    .strip_prefix(&temporary_path)
                    .ok()
                    .or_else(|| {
                        relative
                            .as_ref()
                            .and_then(|relative| file.strip_prefix(relative).ok())
                    })
                    .unwrap_or(&file);
                let name = logical
                    .components()
                    .filter_map(|part| match part {
                        std::path::Component::Normal(value) => Some(
                            value
                                .to_str()
                                .ok_or_else(|| invalid("archive paths must be UTF-8")),
                        ),
                        _ => None,
                    })
                    .collect::<Result<Vec<_>>>()?
                    .join("/");
                if name.is_empty() {
                    continue;
                }
                logical_path(&name)?;
                if !names.insert(name.clone()) {
                    return Err(invalid(format!("duplicate archive path `{name}`")));
                }
                let metadata = fs::metadata(&file)?;
                let modified: DateTime<Utc> = metadata.modified()?.into();
                let file_options = options.last_modified_time(
                    zip::DateTime::try_from(modified.naive_utc()).unwrap_or_default(),
                );
                #[cfg(unix)]
                let file_options = {
                    use std::os::unix::fs::PermissionsExt;
                    file_options.unix_permissions(metadata.permissions().mode())
                };
                if metadata.is_dir() {
                    zip.add_directory(format!("{name}/"), file_options)?;
                } else {
                    zip.start_file(&name, file_options)?;
                    let mut source = File::open(file)?;
                    let mut buffer = [0; 64 * 1024];
                    loop {
                        check_timeout()?;
                        let read = source.read(&mut buffer)?;
                        if read == 0 {
                            break;
                        }
                        std::io::Write::write_all(&mut zip, &buffer[..read])?;
                    }
                }
            }
            zip.finish()?.sync_all()?;
            self.lifecycle.zip_was_created(&path)?;
            self.lifecycle
                .event("BackupZipWasCreated", json!({"path": path}))
                .await?;
            if self.config.backup.verify_backup {
                verify_archive(&path, names.len(), self.config.backup.password.as_deref())?;
            }
            let mut report = BackupReport {
                filename,
                file_count: names.len(),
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
                        if !cfg.continue_on_failure {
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
                return Err(Error::Backup("backup failed on all destinations".into()));
            }
            Ok(report)
        })
    }
}
pub fn verify_archive(path: &Path, expected: usize, password: Option<&str>) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    if archive.is_empty() || archive.len() != expected {
        return Err(Error::Verification(
            "archive entry count does not match manifest".into(),
        ));
    }
    for index in 0..archive.len() {
        let mut file = if let Some(password) = password {
            archive.by_index_decrypt(index, password.as_bytes())?
        } else {
            archive.by_index(index)?
        };
        std::io::copy(&mut file, &mut std::io::sink())?;
    }
    Ok(())
}
