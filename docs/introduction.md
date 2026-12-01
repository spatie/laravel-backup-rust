---
title: Introduction
weight: 1
---

- Create a ZIP containing selected application files and native database dumps.
- Store archives on one or more Laravel storage disks.
- Clean old archives with calendar-based retention and storage limits.
- Monitor backup age, storage consumption and disk reachability.
- Send Laravel notifications through mail, Slack, Discord or JSON webhooks.
- Follow the [installation guide](installation-and-setup.md) to register the provider and configure the application, then run:

```sh
cargo run --features database-sqlite -- backup:run
```

## License

- The package uses the [MIT license](https://github.com/spatie/laravel-backup-rust/blob/main/LICENSE.md).
- Install [`spatie-laravel-backup` 0.1.1 from crates.io](https://crates.io/crates/spatie-laravel-backup).
