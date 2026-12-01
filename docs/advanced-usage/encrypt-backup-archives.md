---
title: Encrypt backup archives
weight: 4
---

- Set `BACKUP_ARCHIVE_PASSWORD` in the application's environment to encrypt archives before storage. The provider uses AES-256 by default.
- Alternatively, configure a password and algorithm explicitly:

```rust
use spatie_backup::{Config, config::Encryption};

let mut config = Config::default();
config.backup.password = Some("example-only-password".into());
config.backup.encryption = Encryption::Aes256;
config.backup.verify_backup = true;
# config.validate()?;
# assert!(!format!("{config:?}").contains("example-only-password"));
# Ok::<(), spatie_backup::Error>(())
```

- Load production passwords from a secret store, not source code. Generated JSON configuration includes the password; keep it out of version control.
- Supported JSON values are `none`, `default`, `aes128`, `aes192` and `aes256`. `default` selects AES-256.
- Encryption requires a nonempty password and an algorithm other than `none`. ZIP entry names remain visible.
- Verification decrypts and reads each entry before publication. It does not replace a restore drill.
- Keep the password separately from the backup and test your extraction tool. macOS Archive Utility does not support these encrypted ZIPs; use an AES-capable extractor such as [The Unarchiver](https://theunarchiver.com/) or [BetterZip](https://macitbetter.com/).
