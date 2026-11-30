# Changelog

## Unreleased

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

## 0.1.0

Initial unpublished application backup package.
