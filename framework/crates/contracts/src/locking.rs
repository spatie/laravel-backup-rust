use crate::Result;
pub trait LockGuard: Send {}
pub trait AtomicLocks: Send + Sync {
    /// A guard owns the lease; dropping it releases the lock.
    fn acquire(&self, name: &str) -> Result<Option<Box<dyn LockGuard>>>;
}
