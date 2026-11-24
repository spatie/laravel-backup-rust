use crate::{Result, invalid, logical_path};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use spatie_laravel_contracts::Disk;
use std::{collections::BTreeMap, io::Read};

#[derive(Default)]
pub struct Storage {
    disks: BTreeMap<String, Box<dyn Disk + Send>>,
    pub backup_options: BTreeMap<String, BTreeMap<String, String>>,
}
impl Storage {
    pub fn add(&mut self, name: impl Into<String>, disk: impl Disk + Send + 'static) {
        self.disks.insert(name.into(), Box::new(disk));
    }
    pub fn disk(&self, name: &str) -> Result<&(dyn Disk + Send)> {
        self.disks
            .get(name)
            .map(|disk| disk.as_ref())
            .ok_or_else(|| invalid(format!("disk `{name}` is not configured")))
    }
    pub fn disk_mut(&mut self, name: &str) -> Result<&mut (dyn Disk + Send + 'static)> {
        self.disks
            .get_mut(name)
            .map(|disk| disk.as_mut())
            .ok_or_else(|| invalid(format!("disk `{name}` is not configured")))
    }
    pub fn local_roots(&self) -> Vec<std::path::PathBuf> {
        self.disks
            .values()
            .filter_map(|disk| disk.local_root())
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Backup {
    pub path: String,
    pub date: DateTime<Utc>,
    pub size_in_bytes: u64,
}
impl Backup {
    pub fn stream(&self, disk: &dyn Disk) -> Result<Box<dyn Read + Send>> {
        Ok(disk.read(&self.path)?)
    }
    pub fn delete(&self, disk: &mut dyn Disk) -> Result<()> {
        Ok(disk.delete(&self.path)?)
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
    pub fn backups(&self, storage: &Storage, timezone: chrono_tz::Tz) -> Result<BackupCollection> {
        let prefix = format!("{}/", self.backup_name);
        let mut backups = Vec::new();
        for entry in storage
            .disk(&self.disk_name)?
            .list_metadata(&self.backup_name)?
        {
            let Some(basename) = entry.path.strip_prefix(&prefix) else {
                continue;
            };
            if basename.contains('/') || !basename.ends_with(".zip") {
                continue;
            }
            logical_path(&entry.path)?;
            let date = NaiveDateTime::parse_from_str(basename, "%Y-%m-%d-%H-%M-%S.zip")
                .ok()
                .and_then(|date| timezone.from_local_datetime(&date).earliest())
                .map(|date| date.with_timezone(&Utc))
                .or_else(|| DateTime::from_timestamp(entry.modified, 0))
                .ok_or_else(|| invalid("invalid backup modification timestamp"))?;
            backups.push(Backup {
                path: entry.path,
                date,
                size_in_bytes: entry.size,
            });
        }
        backups.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.path.cmp(&a.path)));
        Ok(BackupCollection(backups))
    }
    pub fn summary(&self, storage: &Storage, timezone: chrono_tz::Tz) -> serde_json::Value {
        match self.backups(storage, timezone) {
            Ok(backups) => backups.summary(),
            Err(error) => serde_json::json!({"error": error.to_string()}),
        }
    }
    pub fn write(&self, storage: &mut Storage, path: &std::path::Path) -> Result<()> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| invalid("invalid archive filename"))?;
        let options = storage
            .backup_options
            .get(&self.disk_name)
            .cloned()
            .unwrap_or_default();
        storage.disk_mut(&self.disk_name)?.write_with_headers(
            &format!("{}/{filename}", self.backup_name),
            &mut std::fs::File::open(path)?,
            &options,
        )?;
        Ok(())
    }
}
