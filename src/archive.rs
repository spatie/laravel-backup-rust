use crate::{
    Error, Manifest, Result,
    config::{BackupConfig, Compression, Encryption},
    files::absolute,
    invalid, logical_path,
};
use chrono::{DateTime, Utc};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(crate) fn create(
    config: &BackupConfig,
    manifest: &Manifest,
    temporary: &Path,
    path: &Path,
    check_timeout: impl Fn() -> Result<()>,
) -> Result<usize> {
    let mut zip = ZipWriter::new(File::create(path)?);
    let options = file_options(config);
    let relative = config
        .source
        .files
        .relative_path
        .as_deref()
        .map(absolute)
        .transpose()?;
    let temporary = absolute(temporary)?;
    let mut names = HashSet::new();
    for file in &manifest.files {
        check_timeout()?;
        let file = absolute(file)?;
        let logical = file
            .strip_prefix(&temporary)
            .ok()
            .or_else(|| {
                relative
                    .as_ref()
                    .and_then(|relative| file.strip_prefix(relative).ok())
            })
            .unwrap_or(&file);
        let name = entry_name(logical)?;
        if name.is_empty() {
            continue;
        }
        logical_path(&name)?;
        if !names.insert(name.clone()) {
            return Err(invalid(format!("duplicate archive path `{name}`")));
        }
        let metadata = fs::metadata(&file)?;
        let modified: DateTime<Utc> = metadata.modified()?.into();
        let file_options = options
            .last_modified_time(zip::DateTime::try_from(modified.naive_utc()).unwrap_or_default());
        #[cfg(unix)]
        let file_options = {
            use std::os::unix::fs::PermissionsExt;
            file_options.unix_permissions(metadata.permissions().mode())
        };
        if metadata.is_dir() {
            zip.add_directory(format!("{name}/"), file_options)?;
        } else {
            zip.start_file(&name, file_options)?;
            let mut source = File::open(file)?;
            let mut buffer = [0; 64 * 1024];
            loop {
                check_timeout()?;
                let read = source.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                zip.write_all(&buffer[..read])?;
            }
        }
    }
    zip.finish()?.sync_all()?;
    Ok(names.len())
}

fn file_options(config: &BackupConfig) -> zip::write::FileOptions<'_, 'static, ()> {
    let destination = &config.destination;
    let method = match destination.compression_method {
        Compression::Store => CompressionMethod::Stored,
        Compression::Deflate => CompressionMethod::Deflated,
        Compression::Bzip2 => CompressionMethod::Bzip2,
        Compression::Xz => CompressionMethod::Xz,
    };
    let level = match destination.compression_method {
        Compression::Store => None,
        Compression::Bzip2 | Compression::Xz if destination.compression_level == 0 => Some(9),
        _ => Some(destination.compression_level),
    };
    let options = SimpleFileOptions::default()
        .compression_method(method)
        .compression_level(level)
        .large_file(true);
    let Some(password) = config
        .password
        .as_ref()
        .filter(|password| !password.is_empty())
    else {
        return options;
    };
    let mode = match config.encryption {
        Encryption::None => return options,
        Encryption::Aes128 => AesMode::Aes128,
        Encryption::Aes192 => AesMode::Aes192,
        Encryption::Default | Encryption::Aes256 => AesMode::Aes256,
    };
    options.with_aes_encryption(mode, password)
}

fn entry_name(path: &Path) -> Result<String> {
    path.components()
        .filter_map(|part| match part {
            std::path::Component::Normal(value) => Some(
                value
                    .to_str()
                    .ok_or_else(|| invalid("archive paths must be UTF-8")),
            ),
            _ => None,
        })
        .collect::<Result<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

/// Read every archive entry, validating its count, decryption and integrity.
pub fn verify_archive(path: &Path, expected: usize, password: Option<&str>) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    if archive.is_empty() || archive.len() != expected {
        return Err(Error::Verification {
            expected,
            actual: archive.len(),
        });
    }
    for index in 0..archive.len() {
        let mut file = if let Some(password) = password {
            archive.by_index_decrypt(index, password.as_bytes())?
        } else {
            archive.by_index(index)?
        };
        std::io::copy(&mut file, &mut std::io::sink())?;
    }
    Ok(())
}
