# A modern backup solution for Laravel apps

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-backup-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-backup-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE.md)

This package creates a backup of your application. The backup is a zip file that contains all files in the directories you specify along with a dump of your database. The backup can be stored on any of the filesystems you have configured.

Not feeling paranoid enough about backups? No problem! You can backup your application to multiple filesystems at once.

## Support us

[<img src="https://spatie.be/github-ad-image/spatie-backup.jpg" alt="Support Spatie's open source work" width="419px" />](https://spatie.be/github-ad-click/spatie-backup)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.89 or newer, edition 2024, and a C compiler for bundled SQLite. This private package is not published on crates.io. Use a local path dependency:

```toml
[dependencies]
spatie-backup = { path = "../laravel-backup-rust" }
```

The repository bundles its own framework contracts and development runtime in `framework/`.

## Usage

Once installed you can run:

```sh
cargo run -- backup:run --config=backup.json
```

Read the [v1 documentation](docs/introduction.md) for installation, taking backups, cleaning up old backups, monitoring and notifications. See [PARITY.md](PARITY.md) for deliberate differences and verification limits, and [FRAMEWORK-ADDITIONS.md](FRAMEWORK-ADDITIONS.md) for the replaceable host boundary.

Rust 2024, minimum Rust 1.89. This package is not published on crates.io.

## Testing

See [docs/testing.md](docs/testing.md) for formatting, strict Clippy, tests, executable documentation, rustdoc and dependency audits, including the bundled framework.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](SECURITY.md).

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-backup-rust/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
