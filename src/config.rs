use crate::{Result, invalid, logical_path};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Package configuration stored in Laravel's typed configuration repository.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Archive sources, destinations and execution policy.
    pub backup: BackupConfig,
    /// Notification routes and message settings.
    pub notifications: crate::notifications::NotificationsConfig,
    /// Destinations and thresholds to monitor.
    pub monitor_backups: Vec<MonitoredBackupConfig>,
    /// Archive retention and cleanup retry policy.
    pub cleanup: CleanupConfig,
    /// Emit activity logs through Laravel's tracing subscriber.
    pub log_enabled: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            backup: BackupConfig::default(),
            notifications: crate::notifications::NotificationsConfig::default(),
            monitor_backups: vec![MonitoredBackupConfig::default()],
            cleanup: CleanupConfig::default(),
            log_enabled: true,
        }
    }
}

/// Archive settings. Passwords are omitted from debug output, not JSON serialization.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackupConfig {
    /// Logical directory used on each destination disk.
    pub name: String,
    /// File paths and Laravel database connection names.
    pub source: SourceConfig,
    /// Disk names and archive compression settings.
    pub destination: DestinationConfig,
    /// Parent directory for automatically removed per-run temporary directories.
    pub temporary_directory: PathBuf,
    /// Archive encryption password. Keep serialized configuration out of version control.
    pub password: Option<String>,
    /// Encryption used when a non-empty password is configured.
    pub encryption: Encryption,
    /// Read back all archive entries before publication.
    pub verify_backup: bool,
    /// Optional dump compressor name: `gzip`, `bzip2`, or a registered extension.
    pub database_dump_compressor: Option<String>,
    /// Optional strftime timestamp appended to dump filenames.
    pub database_dump_file_timestamp_format: Option<String>,
    /// Use database names or connection names in dump filenames.
    pub database_dump_filename_base: DumpFilenameBase,
    /// Override the dump extension without a leading dot; empty uses the driver's default.
    pub database_dump_file_extension: String,
    /// IANA timezone for archive filenames, retention buckets and notification dates.
    pub timezone: String,
    /// Number of backup attempts; must be at least one.
    pub tries: u32,
    /// Delay between attempts in seconds.
    pub retry_delay: u64,
}
impl std::fmt::Debug for BackupConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupConfig")
            .field("name", &self.name)
            .field("source", &self.source)
            .field("destination", &self.destination)
            .field("temporary_directory", &self.temporary_directory)
            .field("encryption", &self.encryption)
            .field("timezone", &self.timezone)
            .finish_non_exhaustive()
    }
}
impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            name: "laravel-backup".into(),
            source: SourceConfig::default(),
            destination: DestinationConfig::default(),
            temporary_directory: "storage/app/backup-temp".into(),
            password: None,
            encryption: Encryption::Default,
            verify_backup: false,
            database_dump_compressor: None,
            database_dump_file_timestamp_format: None,
            database_dump_filename_base: DumpFilenameBase::Database,
            database_dump_file_extension: String::new(),
            timezone: "UTC".into(),
            tries: 1,
            retry_delay: 0,
        }
    }
}
/// ZIP encryption mode when a password is configured.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encryption {
    /// Do not encrypt the archive, even if a password is present.
    None,
    /// Use AES-256.
    #[default]
    Default,
    /// Use AES-128.
    Aes128,
    /// Use AES-192.
    Aes192,
    /// Use AES-256 explicitly.
    Aes256,
}
/// Base name used for generated database dumps.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DumpFilenameBase {
    /// Database name, or the connection name followed by `-database` for SQLite.
    #[default]
    Database,
    /// Laravel connection name, avoiding collisions between equal database names.
    Connection,
}
/// Application files and named database connections to archive.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceConfig {
    /// File selection and archive-relative paths.
    pub files: SourceFilesConfig,
    /// Laravel connection names. None inherits the final application default; Some(vec![]) disables dumps.
    pub databases: Option<Vec<String>>,
}
/// Source paths and traversal policy.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceFilesConfig {
    /// Files, directories or glob patterns to include.
    pub include: Vec<PathBuf>,
    /// Paths or glob patterns to omit, including their descendants.
    pub exclude: Vec<String>,
    /// Traverse symbolic links. Disabled by default.
    pub follow_links: bool,
    /// Skip permission-denied directories. Other traversal errors still fail.
    pub ignore_unreadable_directories: bool,
    /// Strip this directory prefix from archive entry names.
    pub relative_path: Option<PathBuf>,
}
impl Default for SourceFilesConfig {
    fn default() -> Self {
        Self {
            include: vec![".".into()],
            exclude: vec![
                "vendor".into(),
                "node_modules".into(),
                "storage/framework".into(),
            ],
            follow_links: false,
            ignore_unreadable_directories: false,
            relative_path: None,
        }
    }
}
/// Publication and ZIP compression settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DestinationConfig {
    /// Laravel storage disks receiving each archive.
    pub disks: Vec<String>,
    /// Prefix prepended to archive basenames; cannot contain directories.
    pub filename_prefix: String,
    /// ZIP entry compression algorithm.
    pub compression_method: Compression,
    /// Compression level from 0 to 9; bzip2/xz interpret 0 as level 9.
    pub compression_level: i64,
    /// Keep publishing to other disks after one fails. At least one must succeed.
    pub continue_on_failure: bool,
}
impl Default for DestinationConfig {
    fn default() -> Self {
        Self {
            disks: vec!["local".into()],
            filename_prefix: String::new(),
            compression_method: Compression::Deflate,
            compression_level: 9,
            continue_on_failure: false,
        }
    }
}
/// Compression algorithm for ZIP entries.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compression {
    /// Store entries without compression.
    Store,
    /// Deflate compression, the default.
    #[default]
    Deflate,
    /// Bzip2 compression.
    Bzip2,
    /// XZ compression.
    Xz,
}
/// Named backup directory, disks and health thresholds to monitor.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MonitoredBackupConfig {
    /// Logical backup directory.
    pub name: String,
    /// Laravel storage disk names.
    pub disks: Vec<String>,
    /// Registered health check names and their non-negative thresholds.
    pub health_checks: BTreeMap<String, f64>,
}
impl Default for MonitoredBackupConfig {
    fn default() -> Self {
        Self {
            name: "laravel-backup".into(),
            disks: vec!["local".into()],
            health_checks: BTreeMap::from([
                ("MaximumAgeInDays".into(), 1.0),
                ("MaximumStorageInMegabytes".into(), 5000.0),
            ]),
        }
    }
}
/// Cleanup retry policy and default retention windows.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CleanupConfig {
    /// Used when the manager has no custom cleanup strategy.
    pub default_strategy: StrategyConfig,
    /// Number of cleanup attempts; must be at least one.
    pub tries: u32,
    /// Delay between attempts in seconds.
    pub retry_delay: u64,
}
impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            default_strategy: StrategyConfig::default(),
            tries: 1,
            retry_delay: 0,
        }
    }
}
/// Consecutive calendar retention windows. The newest archive is always protected.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrategyConfig {
    /// Keep every archive in the most recent window.
    pub keep_all_backups_for_days: u32,
    /// Then keep one archive per calendar day for this many days.
    pub keep_daily_backups_for_days: u32,
    /// Then keep one archive per ISO week for this many weeks.
    pub keep_weekly_backups_for_weeks: u32,
    /// Then keep one archive per calendar month for this many months.
    pub keep_monthly_backups_for_months: u32,
    /// Then keep one archive per calendar year for this many years.
    pub keep_yearly_backups_for_years: u32,
    /// Remove oldest retained archives above this binary-megabyte limit, except the newest.
    pub delete_oldest_backups_when_using_more_megabytes_than: Option<u64>,
}
impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            keep_all_backups_for_days: 7,
            keep_daily_backups_for_days: 16,
            keep_weekly_backups_for_weeks: 8,
            keep_monthly_backups_for_months: 4,
            keep_yearly_backups_for_years: 2,
            delete_oldest_backups_when_using_more_megabytes_than: Some(5000),
        }
    }
}
impl Config {
    pub(crate) fn resolve_framework_defaults(&mut self) {
        let config = laravel::config();
        self.backup
            .source
            .databases
            .get_or_insert_with(|| vec![config.database.default.clone()]);
        self.notifications
            .application_name
            .get_or_insert_with(|| format!("{} ({})", config.app.name, config.app.env));
    }

    /// Resolve source and temporary paths against the application's root, not its process CWD.
    pub(crate) fn resolve_paths(&mut self, base_path: &Path) -> Result<()> {
        let base_path = std::path::absolute(base_path)?;
        let files = &mut self.backup.source.files;
        for path in &mut files.include {
            *path = base_path.join(&*path);
        }
        for path in &mut files.exclude {
            *path = base_path
                .join(&*path)
                .to_str()
                .ok_or_else(|| invalid("exclude path must be UTF-8"))?
                .to_owned();
        }
        if let Some(path) = &mut files.relative_path {
            *path = base_path.join(&*path);
        }
        self.backup.temporary_directory = base_path.join(&self.backup.temporary_directory);
        Ok(())
    }

    /// Validate logical paths, compression levels, retries, timezone and health thresholds.
    pub fn validate(&self) -> Result<()> {
        logical_path(&self.backup.name)?;
        if !(0..=9).contains(&self.backup.destination.compression_level) {
            return Err(invalid("compression level must be between 0 and 9"));
        }
        if self.backup.tries == 0 || self.cleanup.tries == 0 {
            return Err(invalid("tries must be at least one"));
        }
        self.backup
            .timezone
            .parse::<chrono_tz::Tz>()
            .map_err(|e| invalid(e.to_string()))?;
        if !self.backup.destination.filename_prefix.is_empty() {
            logical_path(&self.backup.destination.filename_prefix)?;
            if self.backup.destination.filename_prefix.contains('/') {
                return Err(invalid("filename prefix cannot contain directories"));
            }
        }
        for monitor in &self.monitor_backups {
            logical_path(&monitor.name)?;
            for value in monitor.health_checks.values() {
                if !value.is_finite() || *value < 0.0 {
                    return Err(invalid("health thresholds must be finite and non-negative"));
                }
            }
        }
        Ok(())
    }
}
