/// A backup, cleanup, monitoring or notification failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A signal or caller cancelled the operation.
    #[error("backup cancelled")]
    Cancelled,
    /// The backup exceeded its configured timeout.
    #[error("backup timeout exceeded")]
    Timeout,
    /// No destination accepted the backup.
    #[error("backup failed on all destinations")]
    NoSuccessfulDestination,
    /// A native database dump failed.
    #[error(transparent)]
    Dump(#[from] spatie_db_dumper::Error),
    /// Configuration or command input is invalid.
    #[error("invalid configuration: {0}")]
    Invalid(String),
    /// A backup operation supplied by an application failed.
    #[error("backup failed: {0}")]
    Backup(String),
    /// Publishing an archive to a particular disk failed.
    #[error("backup to disk `{disk_name}` failed: {source}")]
    Destination {
        /// The configured Laravel disk name.
        disk_name: String,
        /// The backup's logical directory on the disk.
        backup_name: String,
        /// The underlying storage or I/O error.
        source: Box<Error>,
    },
    /// The completed archive is empty or does not contain the expected number of entries.
    #[error("expected {expected} entries in a nonempty archive, found {actual}")]
    Verification {
        /// Entry count recorded while creating the archive.
        expected: usize,
        /// Entry count in the finished archive.
        actual: usize,
    },
    /// Both an operation and its failure notification failed.
    #[error("{operation}; notification also failed: {notification}")]
    Notification {
        /// The operation that failed first.
        #[source]
        operation: Box<Error>,
        /// The subsequent notification error.
        notification: Box<Error>,
    },
    /// A filesystem operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// JSON configuration or event data could not be read or written.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A Laravel service operation failed, preserving its source.
    #[error(transparent)]
    Framework(Box<dyn std::error::Error + Send + Sync>),
    /// ZIP creation, decryption or integrity checking failed.
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    /// A source directory could not be traversed.
    #[error(transparent)]
    Walk(#[from] walkdir::Error),
    /// A source glob pattern is invalid.
    #[error(transparent)]
    GlobPattern(#[from] glob::PatternError),
    /// Expanding a source glob failed.
    #[error(transparent)]
    Glob(#[from] glob::GlobError),
    /// A blocking dump task could not finish.
    #[error(transparent)]
    Task(#[from] tokio::task::JoinError),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        // Laravel exposes its standard error chain through this boxed conversion.
        Self::Framework(error.into())
    }
}

/// A result returned by backup operations.
pub type Result<T> = std::result::Result<T, Error>;
