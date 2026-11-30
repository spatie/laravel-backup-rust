use crate::{Result, invalid, logical_path};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub backup: BackupConfig,
    pub notifications: crate::notifications::NotificationsConfig,
    pub monitor_backups: Vec<MonitoredBackupConfig>,
    pub cleanup: CleanupConfig,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackupConfig {
    pub name: String,
    pub source: SourceConfig,
    pub destination: DestinationConfig,
    pub temporary_directory: PathBuf,
    pub password: Option<String>,
    pub encryption: Encryption,
    pub verify_backup: bool,
    pub database_dump_compressor: Option<String>,
    pub database_dump_file_timestamp_format: Option<String>,
    pub database_dump_filename_base: DumpFilenameBase,
    pub database_dump_file_extension: String,
    pub timezone: String,
    pub tries: u32,
    pub retry_delay: u64,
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
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encryption {
    None,
    #[default]
    Default,
    Aes128,
    Aes192,
    Aes256,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DumpFilenameBase {
    #[default]
    Database,
    Connection,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceConfig {
    pub files: SourceFilesConfig,
    pub databases: Vec<String>,
}
impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            files: SourceFilesConfig::default(),
            databases: vec!["postgres".into()],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceFilesConfig {
    pub include: Vec<PathBuf>,
    pub exclude: Vec<String>,
    pub follow_links: bool,
    pub ignore_unreadable_directories: bool,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DestinationConfig {
    pub disks: Vec<String>,
    pub filename_prefix: String,
    pub compression_method: Compression,
    pub compression_level: i64,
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
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compression {
    Store,
    #[default]
    Deflate,
    Bzip2,
    Xz,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MonitoredBackupConfig {
    pub name: String,
    pub disks: Vec<String>,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CleanupConfig {
    pub default_strategy: StrategyConfig,
    pub tries: u32,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrategyConfig {
    pub keep_all_backups_for_days: u32,
    pub keep_daily_backups_for_days: u32,
    pub keep_weekly_backups_for_weeks: u32,
    pub keep_monthly_backups_for_months: u32,
    pub keep_yearly_backups_for_years: u32,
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
