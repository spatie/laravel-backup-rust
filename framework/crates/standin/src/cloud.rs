//! Streaming S3 (including compatible endpoints), Azure Blob and Google Cloud disks.
use bytes::Bytes;
use futures::{StreamExt, stream::BoxStream};
use object_store::{ObjectStore, ObjectStoreExt, buffered::BufWriter, path::Path, signer::Signer};
use spatie_laravel_contracts::{Disk, Error, Result};
use std::{
    io::Read,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncWriteExt, runtime::Runtime};

pub use object_store::{
    aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::GoogleCloudStorageBuilder,
};

pub struct CloudDisk {
    store: Arc<dyn ObjectStore>,
    signer: Option<Arc<dyn Signer>>,
    runtime: Arc<Runtime>,
    public_url: Option<String>,
}
impl CloudDisk {
    pub fn new(store: Arc<dyn ObjectStore>, public_url: Option<String>) -> Result<Self> {
        Ok(Self {
            store,
            signer: None,
            runtime: Arc::new(Runtime::new().map_err(backend)?),
            public_url,
        })
    }
    pub fn signed<T: ObjectStore + Signer>(store: T, public_url: Option<String>) -> Result<Self> {
        let store = Arc::new(store);
        let mut disk = Self::new(store.clone(), public_url)?;
        disk.signer = Some(store);
        Ok(disk)
    }
}
impl Disk for CloudDisk {
    fn metadata(&self, key: &str) -> Result<spatie_laravel_contracts::FileMetadata> {
        let meta = self
            .runtime
            .block_on(self.store.head(&path(key)?))
            .map_err(backend)?;
        Ok(spatie_laravel_contracts::FileMetadata {
            path: meta.location.to_string(),
            size: meta.size,
            modified: meta.last_modified.timestamp(),
        })
    }
    fn list_metadata(&self, prefix: &str) -> Result<Vec<spatie_laravel_contracts::FileMetadata>> {
        let prefix = if prefix.is_empty() {
            None
        } else {
            Some(path(prefix)?)
        };
        self.runtime.block_on(async {
            let mut stream = self.store.list(prefix.as_ref());
            let mut files = Vec::new();
            while let Some(item) = stream.next().await {
                let meta = item.map_err(backend)?;
                files.push(spatie_laravel_contracts::FileMetadata {
                    path: meta.location.to_string(),
                    size: meta.size,
                    modified: meta.last_modified.timestamp(),
                });
            }
            files.sort_by(|a, b| a.path.cmp(&b.path));
            Ok(files)
        })
    }
    fn put(&mut self, key: &str, bytes: &[u8]) -> Result<()> {
        self.write(key, &mut std::io::Cursor::new(bytes))
            .map(|_| ())
    }
    fn get(&self, key: &str) -> Result<Vec<u8>> {
        let mut output = Vec::new();
        self.read(key)?.read_to_end(&mut output).map_err(backend)?;
        Ok(output)
    }
    fn read(&self, key: &str) -> Result<Box<dyn Read + Send>> {
        let result = self
            .runtime
            .block_on(self.store.get(&path(key)?))
            .map_err(backend)?;
        Ok(Box::new(CloudReader {
            runtime: self.runtime.clone(),
            stream: result.into_stream(),
            chunk: Bytes::new(),
        }))
    }
    fn write(&mut self, key: &str, reader: &mut dyn Read) -> Result<u64> {
        self.write_with_headers(key, reader, &std::collections::BTreeMap::new())
    }
    fn write_with_headers(
        &mut self,
        key: &str,
        reader: &mut dyn Read,
        headers: &std::collections::BTreeMap<String, String>,
    ) -> Result<u64> {
        let path = path(key)?;
        let mut attributes = object_store::Attributes::new();
        for (name, value) in headers {
            if value.contains(['\r', '\n', '\0']) {
                return Err(Error::Invalid("invalid object header".into()));
            }
            let attribute = match name.to_ascii_lowercase().replace('-', "").as_str() {
                "contenttype" => object_store::Attribute::ContentType,
                "cachecontrol" => object_store::Attribute::CacheControl,
                "contentdisposition" => object_store::Attribute::ContentDisposition,
                "contentencoding" => object_store::Attribute::ContentEncoding,
                "contentlanguage" => object_store::Attribute::ContentLanguage,
                _ => {
                    let key = name.strip_prefix("metadata:").ok_or_else(|| {
                        Error::Invalid(format!("unsupported object header: {name}"))
                    })?;
                    object_store::Attribute::Metadata(key.to_owned().into())
                }
            };
            attributes.insert(attribute, value.clone().into());
        }
        self.runtime.block_on(async {
            let mut writer = BufWriter::with_capacity(self.store.clone(), path, 8 * 1024 * 1024)
                .with_max_concurrency(1)
                .with_attributes(attributes);
            let result = async {
                let mut buffer = [0u8; 64 * 1024];
                let mut total = 0;
                loop {
                    let read = reader.read(&mut buffer).map_err(backend)?;
                    if read == 0 {
                        break;
                    }
                    writer.write_all(&buffer[..read]).await.map_err(backend)?;
                    total += read as u64;
                }
                writer.shutdown().await.map_err(backend)?;
                Ok(total)
            }
            .await;
            if result.is_err() {
                writer.abort().await.map_err(backend)?;
            }
            result
        })
    }
    fn delete(&mut self, key: &str) -> Result<()> {
        match self.runtime.block_on(self.store.delete(&path(key)?)) {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(backend(error)),
        }
    }
    fn files(&self, prefix: &str) -> Result<Vec<String>> {
        let prefix = if prefix.is_empty() {
            None
        } else {
            Some(path(prefix)?)
        };
        self.runtime.block_on(async {
            let mut stream = self.store.list(prefix.as_ref());
            let mut files = Vec::new();
            while let Some(item) = stream.next().await {
                files.push(item.map_err(backend)?.location.to_string());
            }
            files.sort();
            Ok(files)
        })
    }
    fn url(&self, key: &str) -> Result<String> {
        let key = path(key)?;
        let base = self
            .public_url
            .as_ref()
            .ok_or_else(|| Error::Invalid("cloud disk is private".into()))?;
        let mut url = url::Url::parse(base).map_err(backend)?;
        url.path_segments_mut()
            .map_err(|_| Error::Invalid("public disk URL cannot be a base".into()))?
            .pop_if_empty()
            .extend(key.parts().map(|part| part.as_ref().to_owned()));
        Ok(url.to_string())
    }
    fn temporary_url(&self, key: &str, expires_at: u64) -> Result<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(backend)?
            .as_secs();
        let ttl = expires_at
            .checked_sub(now)
            .filter(|seconds| *seconds > 0 && *seconds <= 604800)
            .ok_or_else(|| {
                Error::Invalid("signed URL expiry must be in the next seven days".into())
            })?;
        let signer = self
            .signer
            .as_ref()
            .ok_or_else(|| Error::Invalid("cloud signing is not configured".into()))?;
        Ok(self
            .runtime
            .block_on(signer.signed_url(http::Method::GET, &path(key)?, Duration::from_secs(ttl)))
            .map_err(backend)?
            .to_string())
    }
}
struct CloudReader {
    runtime: Arc<Runtime>,
    stream: BoxStream<'static, object_store::Result<Bytes>>,
    chunk: Bytes,
}
impl Read for CloudReader {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        while self.chunk.is_empty() {
            match self.runtime.block_on(self.stream.next()) {
                Some(Ok(chunk)) => self.chunk = chunk,
                Some(Err(error)) => return Err(std::io::Error::other(error)),
                None => return Ok(0),
            }
        }
        let size = output.len().min(self.chunk.len());
        output[..size].copy_from_slice(&self.chunk.split_to(size));
        Ok(size)
    }
}
fn path(key: &str) -> Result<Path> {
    if key.is_empty()
        || key.contains(['\\', ':'])
        || key.chars().any(char::is_control)
        || key
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::Invalid("invalid cloud key".into()));
    }
    Path::parse(key).map_err(backend)
}
fn backend(error: impl std::fmt::Display) -> Error {
    Error::Backend(error.to_string())
}
