# Changelog

## Unreleased

- Isolate backup inventories and cleanup from nested backup names.
- Count the protected newest backup in its retention bucket.
- Reject webhook redirects and redact webhook URLs from delivery errors.
- Recover container resolution after a service factory panics, including the bundled runtime.
- Update db-dumper to preserve SQLite user tables with names such as `sqlitex_data`.

## 0.1.0

Initial local Rust port. See PARITY.md for the upstream revision, supported behavior and verification limits.
