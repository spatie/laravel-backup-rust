---
title: Adding extra files to a backup
weight: 1
---

- Implement `Lifecycle::manifest_was_created` to add paths after source selection and database dumps, but before ZIP creation.
- The hook receives the mutable manifest. The separate `BackupManifestWasCreated` event observes the resulting paths; changing its payload does not change the archive.

```rust
use spatie_backup::{Lifecycle, Manifest, Result};
use std::path::PathBuf;

struct ExtraFiles(Vec<PathBuf>);

#[async_trait::async_trait]
impl Lifecycle for ExtraFiles {
    fn manifest_was_created(&self, manifest: &mut Manifest) -> Result<()> {
        manifest.add_files(self.0.iter().cloned());
        Ok(())
    }
}
# let extra = tempfile::tempdir()?;
# let path = extra.path().join("invoice.csv");
# std::fs::write(&path, "number,total\n1,42\n")?;
# let listener = ExtraFiles(vec![path.clone()]);
# let mut manifest = Manifest::default();
# listener.manifest_was_created(&mut manifest)?;
# assert_eq!(manifest.files, [path]);
# Ok::<(), spatie_backup::Error>(())
```

- Supply existing files or directory entries. Added directories are archive entries, not recursive source selections; add their contents explicitly.
- Added paths still undergo archive-name validation. Duplicate logical paths fail the run.
- Assign the hook to `EventHandler.hooks` to preserve notifications and framework events. See [installation and setup](../installation-and-setup.md#dumping-the-database) for command registration.
