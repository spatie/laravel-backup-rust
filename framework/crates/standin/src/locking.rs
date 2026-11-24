use spatie_laravel_contracts::{
    Error, Result,
    locking::{AtomicLocks, LockGuard},
};
use std::path::PathBuf;
pub struct FileLocks {
    pub directory: PathBuf,
}
struct FileGuard(std::fs::File);
impl LockGuard for FileGuard {}
impl Drop for FileGuard {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}
impl AtomicLocks for FileLocks {
    fn acquire(&self, name: &str) -> Result<Option<Box<dyn LockGuard>>> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_:".contains(&c))
        {
            return Err(Error::Invalid("invalid lock name".into()));
        }
        std::fs::create_dir_all(&self.directory).map_err(backend)?;
        let path = self
            .directory
            .join(format!("{}.lock", name.replace(':', "-")));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .map_err(backend)?;
        match fs2::FileExt::try_lock_exclusive(&file) {
            Ok(()) => Ok(Some(Box::new(FileGuard(file)))),
            Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => Ok(None),
            Err(e) => Err(backend(e)),
        }
    }
}
fn backend(error: std::io::Error) -> Error {
    Error::Backend(error.to_string())
}
