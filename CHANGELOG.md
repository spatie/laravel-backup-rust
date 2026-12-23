# Changelog

## 0.1.10 - 2026-12-23

- Prefer existing literal source paths over glob expansion, preserving bracketed includes and exclusions without excluding similarly named directories.
- Warn per destination when storage-limit cleanup deletes archives that age-based retention would keep. Report only successful extra deletions and preserve retention rules, newest-backup protection and command exit codes.
- Verify that archive filenames retain spaces and that false dump flags are skipped while false setter values still apply. Keep the existing rejection of control characters such as tabs in archive entry names.

## 0.1.9 - Unreleased

- Require Package Tools >=0.1.10, <1.0 and use `Package<Config>` internally so nested package providers have distinct identities. The public `impl ServiceProvider` return type is unchanged.
- Keep Laravel Rust >=0.3.0, <1.0 support and test 0.3, 0.4 and latest with compatible Package Tools versions.

## 0.1.8 - 2026-12-17

- Support Laravel Rust 0.4 through Package Tools 0.1.9 while retaining Laravel Rust 0.3 support.
- Run console backup work in a context-aware task to avoid overflowing the scheduler's poll stack, aborting that task if the command is cancelled.
- Refresh dependencies and test Laravel Rust 0.3, 0.4, and the latest release. Thanks to Mohamed Elkmeshi (@MElkmeshi) for #27.

## 0.1.7 - 2026-12-15

- Update the bundled executable's locked ecdsa dependency to 0.17.1 to address RUSTSEC-2026-0675.
- Update walkdir to 3.x while retaining the previous limit of 10 open directory handles, so deeply nested backups do not exhaust file descriptors.
- `Error::Walk` now contains a walkdir 3 error. Applications that name or convert this type must update their direct walkdir dependency to 3.x.

## 0.1.6 - 2026-12-14

- Update spatie-db-dumper to 1.0.3, including its IPv6 database URL fixes.
- Custom dumper factories, lifecycle callbacks and `Error::Dump` now use spatie-db-dumper 1.x types. Applications that name these types must update their direct dependency to 1.x.

## 0.1.5 - 2026-12-09

- Support Laravel Rust 0.3's native database connections and typed configuration. Laravel Rust 0.3 and Package Tools 0.1.8 are now required.
- Refresh locked dependencies and test the supported minimum and latest framework releases.

## 0.1.4 - 2026-12-07

- Require serde_json 1.0.157 or later to address RUSTSEC-2026-0649 and RUSTSEC-2026-0650.

## 0.1.3 - Unreleased

- Allow Laravel Rust and package-tools releases below 1.0 while retaining the existing minimum versions.
- Add lowest/latest Laravel Rust compatibility checks and refresh the yanked pin-project-lite lockfile dependency.

## Unreleased

## 0.1.2

- Preserve Laravel's generated application key and isolated defaults in integration tests while retaining application-specific environment overrides.
- Document native test application setup and use Package Tools 0.1.2.

## 0.1.1

- Resolve inherited database sources and notification labels after application configuration, preserving explicit overrides and empty database lists.
- Use Laravel's application clock for all four console commands, including archive dates, retention and health checks.
- Make SQLite opt-in through `database-sqlite`, matching the existing MySQL/PostgreSQL typed adapters. No database driver is enabled by default.
- Change `backup.source.databases` and `notifications.application_name` to optional values: `None` inherits, while `Some(...)` overrides. Existing JSON arrays and strings remain explicit overrides.
- Document 0.1.0 migration steps and test late application defaults, overrides and frozen-clock commands.

## 0.1.0

- Rename the Cargo package to `spatie-laravel-backup`, retaining `spatie_backup` imports.
- Install config, transient services and commands through the package-tools provider function.
- Add typed lifecycle events, native Slack/Discord/webhook notifications and typed mail routes with sender overrides.
- Honor application-root paths and environment-backed backup names; allow backup activity logging to be disabled.
- Format notification dates in the configured backup timezone.
- Test application container overrides, custom notifications and native channel delivery.
- Isolate backup inventories and cleanup from nested backup names.
- Count the protected newest backup in its retention bucket.
- Reject webhook redirects and redact webhook URLs from delivery errors.
- Recover container resolution after a service factory panics, including the bundled runtime.
- Update db-dumper to preserve SQLite user tables with names such as `sqlitex_data`.
