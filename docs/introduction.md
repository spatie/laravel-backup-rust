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
cargo run -- backup:run
```

## License

- The package uses the [MIT license](https://github.com/spatie/laravel-backup-rust/blob/main/LICENSE.md).
- Install from the public Git repository. The package is not published on crates.io.
