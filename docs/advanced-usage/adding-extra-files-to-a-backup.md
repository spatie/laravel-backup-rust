---
title: Adding extra files to a backup
weight: 1
---

The package ships with a BackupManifestWasCreated event that enables you to add additional files to the backup zip file.

When backup process starts, the package will create a manifest of all file that are selected for backup. Once the manifest has been created, a zip file is made containing all the files in the manifest. The zip file will be copied to the backup destinations you configured.

However, if you have cases where you need to add additional files to a particular backup, you can do so, between the creation of the manifest and the creation of the zip file.

Right after the manifest is created and **before** the zip file is created the `BackupManifestWasCreated` event is fired. This is what it looks like:

```rust
use spatie_backup::notifications::Event;
use spatie_backup::Manifest;
# let manifest = Manifest::default();

let event = Event {
    name: "BackupManifestWasCreated".into(),
    payload: serde_json::json!({"files": manifest.files}),
};
# assert_eq!(event.payload["files"], serde_json::json!([]));
```

You can use the `Lifecycle::manifest_was_created` hook to add extra files to the manifest as in the example below where the extra files are passed as an array to the `add_files()` method. Unlike the observational event above, this hook receives the mutable manifest.

```rust
use spatie_backup::{Lifecycle, Manifest};
# use spatie_backup::Result;
# use std::path::PathBuf;
# struct Listener { path1: PathBuf, path2: PathBuf }
# #[async_trait::async_trait]
# impl Lifecycle for Listener {
fn manifest_was_created(&self, manifest: &mut Manifest) -> Result<()> {
    manifest.add_files([self.path1.clone(), self.path2.clone()]);
    Ok(())
}
# }
# let listener = Listener { path1: "path1".into(), path2: "path2".into() };
# let mut manifest = Manifest::default();
# listener.manifest_was_created(&mut manifest)?;
# assert_eq!(manifest.files, [PathBuf::from("path1"), PathBuf::from("path2")]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Assign an instance to `manager.lifecycle`. When using an `EventHandler`, assign it to `handler.hooks` so notifications and the framework event bus remain enabled.
