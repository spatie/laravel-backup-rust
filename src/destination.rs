use crate::{Result, invalid, logical_path};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use futures_util::TryStreamExt;
use laravel::{config::filesystems::DiskConfig, storage::Disk};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// Laravel disks and local roots excluded from backup sources.
#[derive(Default)]
pub struct Storage {
    disks: BTreeMap<String, Disk>,
    local_roots: Vec<PathBuf>,
}
impl Storage {
    /// Use the active application's disks and discover its local destination roots.
    pub fn from_framework() -> Self {
        let mut storage = Self::default();
        let config = laravel::config();
        for disk in config.filesystems.disks.values() {
            if let DiskConfig::Local(local) = disk {
                storage
                    .local_roots
                    .push(config.app.base_path.join(&local.root));
            }
        }
        storage
    }
    /// Add a disk override, tracking local roots for automatic source exclusions.
    pub fn add(&mut self, name: impl Into<String>, config: impl Into<DiskConfig>) -> Result<()> {
        let config = config.into();
        let local_root = match &config {
            DiskConfig::Local(local) => Some(laravel::config().app.base_path.join(&local.root)),
            _ => None,
        };
        let disk = laravel::storage::build(config)?;
        self.local_roots.extend(local_root);
        self.disks.insert(name.into(), disk);
        Ok(())
    }
    /// Resolve an override or a disk registered in Laravel.
    pub fn disk(&self, name: &str) -> Result<Disk> {
        match self.disks.get(name) {
            Some(disk) => Ok(disk.clone()),
            None => Ok(laravel::storage::disk(name)?),
        }
    }
    /// Local disk roots that must not be recursively backed up.
    pub fn local_roots(&self) -> &[PathBuf] {
        &self.local_roots
    }
}

impl std::fmt::Debug for Storage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Storage")
            .field("disks", &self.disks.keys())
            .field("local_roots", &self.local_roots)
            .finish()
    }
}

/// A snapshot of an archive's metadata on a storage disk.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Backup {
    /// Logical archive path relative to the disk root.
    pub path: String,
    /// Creation date from the filename, falling back to the modification time.
    pub date: DateTime<Utc>,
    /// Stored archive size in bytes.
    pub size_in_bytes: u64,
}
impl Backup {
    /// Stream the stored archive without loading it into memory.
    pub async fn stream(&self, disk: &Disk) -> Result<laravel::storage::ReadFile> {
        Ok(disk.read_stream(&self.path).await?)
    }
    /// Delete the stored archive. This metadata snapshot remains unchanged.
    pub async fn delete(&self, disk: &Disk) -> Result<()> {
        Ok(disk.delete(&self.path).await?)
    }
}
/// An immutable metadata snapshot, ordered newest first, then descending by path.
///
/// Construction and JSON deserialization both enforce the ordering used by retention.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Backup>")]
pub struct BackupCollection(Vec<Backup>);

impl From<Vec<Backup>> for BackupCollection {
    fn from(backups: Vec<Backup>) -> Self {
        Self::new(backups)
    }
}

impl BackupCollection {
    /// Build an inventory from metadata in any order.
    pub fn new(backups: impl IntoIterator<Item = Backup>) -> Self {
        let mut backups: Vec<_> = backups.into_iter().collect();
        backups.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.path.cmp(&a.path)));
        Self(backups)
    }

    /// Iterate over backups from newest to oldest.
    pub fn iter(&self) -> std::slice::Iter<'_, Backup> {
        self.0.iter()
    }

    /// The newest backup, or `None` for an empty destination.
    pub fn newest(&self) -> Option<&Backup> {
        self.0.first()
    }
    /// The oldest backup, or `None` for an empty destination.
    pub fn oldest(&self) -> Option<&Backup> {
        self.0.last()
    }
    /// Total stored bytes at inventory time.
    pub fn size(&self) -> u64 {
        self.0.iter().map(|backup| backup.size_in_bytes).sum()
    }
    /// Number of archives in the snapshot.
    pub fn count(&self) -> usize {
        self.0.len()
    }
    /// Whether the snapshot contains no archives.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Notification summary containing count, size, newest and oldest metadata.
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({"count": self.count(), "size": self.size(), "newest": self.newest(), "oldest": self.oldest()})
    }
}
/// A backup directory on a named Laravel storage disk.
#[derive(Clone, Debug)]
pub struct BackupDestination {
    /// Name of the Laravel disk.
    pub disk_name: String,
    /// Logical directory containing this application's archives.
    pub backup_name: String,
}
impl BackupDestination {
    /// Create a destination with a validated relative backup directory.
    pub fn create(disk_name: impl Into<String>, backup_name: impl Into<String>) -> Result<Self> {
        let backup_name = backup_name.into();
        logical_path(&backup_name)?;
        Ok(Self {
            disk_name: disk_name.into(),
            backup_name,
        })
    }
    /// Read a fresh inventory of ZIP files directly inside the backup directory.
    pub async fn backups(
        &self,
        storage: &Storage,
        timezone: chrono_tz::Tz,
    ) -> Result<BackupCollection> {
        let prefix = format!("{}/", self.backup_name);
        let mut backups = Vec::new();
        let disk = storage.disk(&self.disk_name)?;
        let mut entries = disk.files(&self.backup_name);
        while let Some(path) = entries.try_next().await? {
            let Some(basename) = path.strip_prefix(&prefix) else {
                continue;
            };
            if basename.contains('/') || !basename.ends_with(".zip") {
                continue;
            }
            logical_path(&path)?;
            let metadata = disk.metadata(&path).await?;
            let date = NaiveDateTime::parse_from_str(basename, "%Y-%m-%d-%H-%M-%S.zip")
                .ok()
                .and_then(|date| timezone.from_local_datetime(&date).earliest())
                .map(|date| date.with_timezone(&Utc))
                .or_else(|| metadata.last_modified.map(DateTime::<Utc>::from))
                .ok_or_else(|| invalid("invalid backup modification timestamp"))?;
            backups.push(Backup {
                path,
                date,
                size_in_bytes: metadata.size,
            });
        }
        Ok(BackupCollection::new(backups))
    }
    /// Summarize a fresh inventory, representing unreachable disks as an `error` field.
    pub async fn summary(&self, storage: &Storage, timezone: chrono_tz::Tz) -> serde_json::Value {
        match self.backups(storage, timezone).await {
            Ok(backups) => backups.summary(),
            Err(error) => serde_json::json!({"error": error.to_string()}),
        }
    }
    /// Stream a local archive to this destination, preserving its filename.
    pub async fn write(&self, storage: &Storage, path: &std::path::Path) -> Result<()> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| invalid("invalid archive filename"))?;
        let file = tokio::fs::File::open(path).await?;
        storage
            .disk(&self.disk_name)?
            .write_stream(
                &format!("{}/{filename}", self.backup_name),
                tokio_util::io::ReaderStream::new(file),
            )
            .await?;
        Ok(())
    }
}
