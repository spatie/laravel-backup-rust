use crate::{Result, invalid, logical_path};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use futures_util::TryStreamExt;
use laravel::{config::filesystems::DiskConfig, storage::Disk};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default)]
pub struct Storage {
    disks: BTreeMap<String, Disk>,
    local_roots: Vec<PathBuf>,
}
impl Storage {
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
    pub fn add(&mut self, name: impl Into<String>, config: impl Into<DiskConfig>) -> Result<()> {
        let config = config.into();
        if let DiskConfig::Local(local) = &config {
            self.local_roots
                .push(laravel::config().app.base_path.join(&local.root));
        }
        self.disks
            .insert(name.into(), laravel::storage::build(config)?);
        Ok(())
    }
    pub fn disk(&self, name: &str) -> Result<Disk> {
        match self.disks.get(name) {
            Some(disk) => Ok(disk.clone()),
            None => Ok(laravel::storage::disk(name)?),
        }
    }
    pub fn local_roots(&self) -> &[PathBuf] {
        &self.local_roots
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Backup {
    pub path: String,
    pub date: DateTime<Utc>,
    pub size_in_bytes: u64,
}
impl Backup {
    pub async fn stream(&self, disk: &Disk) -> Result<laravel::storage::ReadFile> {
        Ok(disk.read_stream(&self.path).await?)
    }
    pub async fn delete(&self, disk: &Disk) -> Result<()> {
        Ok(disk.delete(&self.path).await?)
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BackupCollection(pub Vec<Backup>);
impl BackupCollection {
    pub fn newest(&self) -> Option<&Backup> {
        self.0.first()
    }
    pub fn oldest(&self) -> Option<&Backup> {
        self.0.last()
    }
    pub fn size(&self) -> u64 {
        self.0.iter().map(|backup| backup.size_in_bytes).sum()
    }
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({"count": self.count(), "size": self.size(), "newest": self.newest(), "oldest": self.oldest()})
    }
}
#[derive(Clone, Debug)]
pub struct BackupDestination {
    pub disk_name: String,
    pub backup_name: String,
}
impl BackupDestination {
    pub fn create(disk_name: impl Into<String>, backup_name: impl Into<String>) -> Result<Self> {
        let backup_name = backup_name.into();
        logical_path(&backup_name)?;
        Ok(Self {
            disk_name: disk_name.into(),
            backup_name,
        })
    }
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
        backups.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.path.cmp(&a.path)));
        Ok(BackupCollection(backups))
    }
    pub async fn summary(&self, storage: &Storage, timezone: chrono_tz::Tz) -> serde_json::Value {
        match self.backups(storage, timezone).await {
            Ok(backups) => backups.summary(),
            Err(error) => serde_json::json!({"error": error.to_string()}),
        }
    }
    pub async fn write(&self, storage: &mut Storage, path: &std::path::Path) -> Result<()> {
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
