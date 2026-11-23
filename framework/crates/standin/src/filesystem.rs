use spatie_laravel_contracts::{Clock, Disk, Error, Result};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Epoch time for persisted timestamps and durable job availability.
pub struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> Duration {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock must be after the Unix epoch")
    }
}

/// Local application storage. The root must not be writable by untrusted processes.
/// Symlinks below it are rejected, but this is not an OS-level sandbox against races.
pub struct LocalDisk {
    root: PathBuf,
    base_url: Option<String>,
}
impl LocalDisk {
    pub fn new(root: impl AsRef<Path>, base_url: Option<String>) -> Result<Self> {
        fs::create_dir_all(&root).map_err(backend)?;
        let root = fs::canonicalize(root).map_err(backend)?;
        Ok(Self { root, base_url })
    }
    fn resolve(&self, key: &str) -> Result<PathBuf> {
        if key.is_empty()
            || key.contains(['\\', ':', '\0'])
            || key.split('/').any(|part| {
                part.is_empty() || part == "." || part == ".." || part.chars().any(char::is_control)
            })
            || Path::new(key)
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(Error::Invalid(
                "disk key must be a relative logical path".into(),
            ));
        }
        let mut path = self.root.clone();
        for part in key.split('/') {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(Error::Invalid("disk paths cannot contain symlinks".into()));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(backend(error)),
            }
        }
        Ok(path)
    }
}
impl Disk for LocalDisk {
    fn local_root(&self) -> Option<PathBuf> {
        Some(self.root.clone())
    }
    fn metadata(&self, key: &str) -> Result<spatie_laravel_contracts::FileMetadata> {
        let metadata = fs::metadata(self.resolve(key)?).map_err(backend)?;
        let modified = metadata
            .modified()
            .map_err(backend)?
            .duration_since(UNIX_EPOCH)
            .map_err(|e| Error::Backend(e.to_string()))?
            .as_secs();
        Ok(spatie_laravel_contracts::FileMetadata {
            path: key.into(),
            size: metadata.len(),
            modified: i64::try_from(modified).map_err(|e| Error::Backend(e.to_string()))?,
        })
    }
    fn put(&mut self, key: &str, bytes: &[u8]) -> Result<()> {
        self.write(key, &mut std::io::Cursor::new(bytes))
            .map(|_| ())
    }
    fn read(&self, key: &str) -> Result<Box<dyn std::io::Read + Send>> {
        Ok(Box::new(
            fs::File::open(self.resolve(key)?).map_err(backend)?,
        ))
    }
    fn write(&mut self, key: &str, reader: &mut dyn std::io::Read) -> Result<u64> {
        let path = self.resolve(key)?;
        let parent = path
            .parent()
            .ok_or_else(|| Error::Invalid("disk path has no parent".into()))?;
        fs::create_dir_all(parent).map_err(backend)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(backend)?;
        let size = std::io::copy(reader, &mut temporary).map_err(backend)?;
        temporary.as_file().sync_all().map_err(backend)?;
        temporary
            .persist(path)
            .map_err(|error| backend(error.error))?;
        Ok(size)
    }
    fn files(&self, prefix: &str) -> Result<Vec<String>> {
        let start = if prefix.is_empty() {
            self.root.clone()
        } else {
            self.resolve(prefix)?
        };
        let mut pending = vec![start];
        let mut keys = Vec::new();
        while let Some(path) = pending.pop() {
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(backend(error)),
            };
            if metadata.file_type().is_symlink() {
                return Err(Error::Invalid("disk paths cannot contain symlinks".into()));
            }
            if metadata.is_dir() {
                for entry in fs::read_dir(path).map_err(backend)? {
                    pending.push(entry.map_err(backend)?.path());
                }
            } else if metadata.is_file() {
                keys.push(
                    path.strip_prefix(&self.root)
                        .unwrap()
                        .components()
                        .map(|part| part.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
        }
        keys.sort();
        Ok(keys)
    }
    fn get(&self, key: &str) -> Result<Vec<u8>> {
        fs::read(self.resolve(key)?).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::NotFound(key.into())
            } else {
                backend(error)
            }
        })
    }
    fn delete(&mut self, key: &str) -> Result<()> {
        match fs::remove_file(self.resolve(key)?) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(backend(error)),
        }
    }
    fn url(&self, key: &str) -> Result<String> {
        self.resolve(key)?;
        let base = self
            .base_url
            .as_ref()
            .ok_or_else(|| Error::Invalid("private disk has no public URL".into()))?;
        let encoded: String = key
            .bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect();
        Ok(format!("{}/{encoded}", base.trim_end_matches('/')))
    }
}
fn backend(error: std::io::Error) -> Error {
    Error::Backend(error.to_string())
}
