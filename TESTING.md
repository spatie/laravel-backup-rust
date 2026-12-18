# Testing

- Install Rust 1.99+, a C compiler, `sqlite3` 3.33+, `gzip` and `bzip2` on PATH.
- On Debian/Ubuntu, install native tools with `sudo apt-get install sqlite3 gzip bzip2`.
- Dependencies are public. CI uses `SPATIE_GITHUB_TOKEN` for Git authentication only when set.
- Run integration tests and doctests separately:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo check --locked --lib --no-default-features --features database-postgres
cargo check --locked --lib --no-default-features --features database-mysql
cargo check --locked --lib --no-default-features --features database-sqlite
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --all-features
cargo audit
```

- `build.rs` recursively discovers every Markdown guide for rustdoc. Keep fixture setup on hidden `#` lines, but keep the demonstrated operation visible and real.
- Tests create disposable files and SQLite databases; never point them at production data. Native SQLite tests are not ignored.
- Repeat both test commands with `cargo +1.99.0` for the minimum compiler. CI checks stable on Linux/macOS/Windows, MSRV on Linux and audits Cargo.lock.
- Missing public docs and Debug implementations are warnings, denied by CI. Selected pedantic/nursery Clippy checks catch redundant cloning, needless mutable references and discarded builders without enabling unrelated style rules.
- `cargo package --locked --all-features` verifies the registry archive. Release publication waits for the required package-tools version to be available on crates.io.
- Consumers must choose a database driver; this package deliberately enables none. CI compiles isolated SQLite-only, MySQL-only and PostgreSQL-only consumers and rejects unwanted SQLx backends, without package dev-dependencies masking feature selection. Compatibility CI covers Laravel Rust 0.3, 0.4 and latest with Package Tools >=0.1.10, <1.0.

## What exercises the real framework

- `tests/commands.rs` registers `service_provider()` in a real application, writes SQLite rows using `laravel::db`, executes all four real console commands, restores files/SQL, executes `schedule:run`, and checks malformed options, missing destinations, retries and real cache-lock release. The standalone binary also runs with a 1 MiB main stack on Unix, matching Windows' default.
- `tests/database.rs` imports actual connection settings and uses native `sqlite3`, gzip and bzip2. It decrypts/extracts the archive, restores it into a fresh database and compares asymmetric row values. A table excluded from the dump stays absent, while a user table beginning with `sqlitex` survives.
- `tests/backup.rs` uses real Laravel local disks for all 20 encryption/compression combinations, output exclusion, mutable hooks, unsafe paths, missing sources, cancellation, corruption and destination failures.
- `tests/cleanup_monitor.rs` checks retention boundaries and real local-disk cleanup/inventory/monitoring.
- `tests/notifications.rs` sends through Laravel's real log-mail transport and typed event listeners. Laravel's own mail capture additionally checks message content and recipients. Missing real mail credentials produce an error rather than passing through a replacement transport. All 31 package message catalogs are checked.
- Notification tests port PHP's single/multiple recipient, configured channels, custom notification and Discord message-limit scenarios. Native HTTP fakes inspect posted JSON without delivering to external webhooks.
- `tests/provider.rs` uses `#[laravel::test]` and native storage fakes to check environment defaults, encrypted backups outside the process CWD, transient service isolation and a custom cleanup strategy used by the actual command.
- Provider regressions change the final application database/name/environment and preserve explicit empty or earlier-default overrides. A deliberately non-current traveled clock verifies real console archive filenames.

No tests contact S3, live SQL servers, real mail recipients or webhooks. The default memory lock test proves contention in one application, not distributed locking. Configure a shared Laravel cache to coordinate processes. Database dump tests use file-backed databases because external dump tools cannot see an in-memory or uncommitted test transaction; wrapping those tests in `refresh_database` would hide the data from the dumper.

`cargo audit` exits successfully without advisory suppression. On 2026-11-30 it reported two unmaintained-dependency warnings: `chrono` 0.4.45 (RUSTSEC-2026-0543) and `chrono-tz` 0.10.4 (RUSTSEC-2026-0555). Neither advisory has a fixed upgrade. These date libraries remain in the backup/retention API; ZIP also uses `chrono`. Replacing them needs separate work. No vulnerability advisory failed the audit. An integration test pass does not establish dependency security.
