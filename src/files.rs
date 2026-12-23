//! File selection and source-path exclusions.

use crate::{Result, config::SourceFilesConfig, invalid};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// Selects files and directories before an archive is created.
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct FileSelection {
    /// Include patterns, exclusions and symlink policy.
    pub config: SourceFilesConfig,
}

impl FileSelection {
    /// Select the given paths or glob patterns, without default exclusions.
    pub fn create(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            config: SourceFilesConfig {
                include: paths.into_iter().collect(),
                exclude: Vec::new(),
                ..Default::default()
            },
        }
    }

    /// Exclude paths or glob patterns from the selection.
    pub fn exclude_files_from(&mut self, paths: impl IntoIterator<Item = String>) -> &mut Self {
        self.config.exclude.extend(paths);
        self
    }

    /// Choose whether to traverse symbolic links. Disabled by default.
    pub fn should_follow_links(&mut self, follow: bool) -> &mut Self {
        self.config.follow_links = follow;
        self
    }

    /// Skip permission-denied directories instead of failing the backup.
    pub fn should_ignore_unreadable_dirs(&mut self, ignore: bool) -> &mut Self {
        self.config.ignore_unreadable_directories = ignore;
        self
    }

    /// Collect unique files and directories, applying configured and caller-supplied exclusions.
    pub fn selected_files(&self, automatic_exclusions: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let mut exclusions = automatic_exclusions
            .iter()
            .map(|p| absolute(p))
            .collect::<Result<Vec<_>>>()?;
        for pattern in &self.config.exclude {
            for path in matching_paths(pattern)? {
                exclusions.push(absolute(&path)?);
            }
        }
        let mut selected = Vec::new();
        let mut seen = HashSet::new();
        let mut includes = Vec::new();
        for pattern in &self.config.include {
            let matches = matching_paths(
                pattern
                    .to_str()
                    .ok_or_else(|| invalid("include path must be UTF-8"))?,
            )?;
            if matches.is_empty() {
                return Err(invalid(format!(
                    "include path does not exist: {}",
                    pattern.display()
                )));
            }
            includes.extend(matches);
        }
        for include in includes {
            let include = absolute(&include)?;
            let walker = walkdir::WalkDir::new(&include)
                .max_open(10)
                .min_depth(usize::from(include.is_dir()))
                .follow_links(self.config.follow_links)
                .into_iter()
                .filter_entry(|entry| {
                    let resolved = fs::canonicalize(entry.path())
                        .unwrap_or_else(|_| entry.path().to_path_buf());
                    !exclusions
                        .iter()
                        .any(|excluded| resolved.starts_with(excluded))
                });
            for entry in walker {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error)
                        if self.config.ignore_unreadable_directories
                            && error.io_error().is_some_and(|e| {
                                e.kind() == std::io::ErrorKind::PermissionDenied
                            }) =>
                    {
                        continue;
                    }
                    Err(error) => return Err(error.into()),
                };
                if entry.file_type().is_symlink() {
                    continue;
                }
                let resolved = fs::canonicalize(entry.path())?;
                if seen.insert(resolved) {
                    selected.push(absolute(entry.path())?);
                }
            }
        }
        Ok(selected)
    }
}

fn matching_paths(pattern: &str) -> Result<Vec<PathBuf>> {
    if Path::new(pattern).exists() {
        return Ok(vec![PathBuf::from(pattern)]);
    }
    let mut paths = Vec::new();
    for path in glob::glob_with(
        pattern,
        glob::MatchOptions {
            require_literal_leading_dot: false,
            ..Default::default()
        },
    )? {
        let path = path?;
        if pattern.contains(['*', '?', '['])
            && matches!(
                path.to_string_lossy().rsplit(['/', '\\']).next(),
                Some("." | "..")
            )
        {
            continue;
        }
        paths.push(path);
    }
    Ok(paths)
}

pub(crate) fn absolute(path: &Path) -> Result<PathBuf> {
    if path.exists() {
        return Ok(fs::canonicalize(path)?);
    }
    let path = std::path::absolute(path)?;
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                clean.pop();
            }
            std::path::Component::CurDir => {}
            part => clean.push(part.as_os_str()),
        }
    }
    Ok(clean)
}
