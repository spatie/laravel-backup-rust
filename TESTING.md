# Testing

From the package directory:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo test --locked --test database -- --ignored
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps
cargo audit
```

The ignored native database test requires `sqlite3` 3.33+, `gzip` and `bzip2` on PATH. It creates databases in a disposable temporary directory, never uses an existing database, restores actual SQL and compares rows. The portable suite requires no database server or external cloud service. SMTP and webhook tests bind ephemeral loopback ports and send real messages/HTTP requests to local test servers.

Check the bundled framework too:

```sh
cargo fmt --manifest-path framework/Cargo.toml --all --check
cargo clippy --locked --manifest-path framework/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path framework/Cargo.toml --workspace
cargo audit --file framework/Cargo.lock
```

The checked-in toolchain pins Rust 1.89. Repeat with `cargo +stable` to test the current compiler. The CI matrix explicitly sets `RUSTUP_TOOLCHAIN` so stable jobs do not accidentally use the pinned MSRV. Linux jobs also run the native SQLite test. macOS/Windows run the portable suite; Unix-only symlink tests are conditional. Root documentation examples run as doctests. Database examples in the dependency that assume live servers are compile-checked rather than executed by doctests.

All 28 Rust examples in the root guide execute. Setup, fixtures and assertions use hidden rustdoc `# ` lines. The cleanup example deletes a real temporary file, and the scheduling example runs successful and failing backup commands. Database-configuration examples prepare native commands without running a database server. The Pusher example checks its APNs payload and routes through an in-memory channel; it does not contact Pusher. Abstract method examples check their signatures against the package traits, not a custom cleanup or health policy.

The db-dumper dependency has its own [native server test instructions](https://github.com/spatie/db-dumper-rust/blob/0a099332bb9a1c3d5be5825b6f5fe1db3bee61ab/docs/testing.md). Do not run those against production databases. See [PARITY.md](PARITY.md) for audit warnings and unverified live cloud behavior. No advisory is ignored by this package.
