# Backup

This package creates a backup of your application. The backup is a zip file that contains all files in the directories you specify along with a dump of your database. The backup can be stored on any of the filesystems you have configured.

Not feeling paranoid enough about backups? No problem! You can backup your application to multiple filesystems at once.

Once installed you can run:

```sh
cargo run -- backup:run --config=backup.json
```

Read the [v1 documentation](docs/introduction.md) for installation, taking backups, cleaning up old backups, monitoring and notifications. See [PARITY.md](PARITY.md) for deliberate differences and verification limits, and [FRAMEWORK-ADDITIONS.md](FRAMEWORK-ADDITIONS.md) for the replaceable host boundary.

Rust 2024, minimum Rust 1.89. This package is not published on crates.io.
