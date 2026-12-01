# Back up your Rust application

Create ZIP archives of application files and database dumps. Store archives on configured disks, remove old backups, and monitor backup health.

```rust
use laravel::config::{database::ConnectionConfig, filesystems::LocalDisk};
use spatie_backup::{service_provider, Config};

# fn main() {
let app = laravel::Application::configure()
#   .replace_env(laravel::config::Env::default())
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.database.add_connection("sqlite", ConnectionConfig::new("sqlite://database/app.sqlite?mode=rwc"));
        config.filesystems.add_disk("backups", LocalDisk::new("storage/backups"));

        let backup = config.section_mut::<Config>();
        backup.backup.source.databases = Some(vec!["sqlite".into()]);
        backup.backup.source.files.include = vec!["app".into(), "database".into()];
        backup.backup.destination.disks = vec!["backups".into()];
        backup.monitor_backups[0].disks = vec!["backups".into()];
    })
    .with_schedule(|schedule, _| {
        schedule.command("backup:clean --isolated").daily_at("01:00");
        schedule.command("backup:run --isolated").daily_at("01:30");
        schedule.command("backup:monitor").daily_at("03:00");
    })
    .create();
# drop(app);
# }
```

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-backup-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-backup-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

All documentation is available [on our documentation site](https://spatie.be/docs/laravel-backup-rust/v1/introduction).

You can install the package with Cargo:

```sh
cargo add spatie-laravel-backup
```

Enable `database-sqlite`, `database-mysql` or `database-postgres` to import typed connection options for that backend. No database driver is enabled by default. For SQLite, use `cargo add spatie-laravel-backup --features database-sqlite`.

Unspecified database sources and notification labels inherit the final application configuration, including changes in `with_config`. See the [0.1.1 upgrade notes](docs/installation-and-setup.md#upgrading-from-010) for explicit overrides and required configuration type changes.

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

Application tests use Laravel's `for_testing` defaults. Add test-specific environment values with `with_envs` so the generated application key and isolated defaults remain intact. See the [testing guide](docs/testing.md).

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All Contributors](https://github.com/spatie/laravel-backup-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
