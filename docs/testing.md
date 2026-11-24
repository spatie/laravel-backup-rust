---
title: Testing
weight: 20
---

Run these checks from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo fmt --manifest-path framework/Cargo.toml --all -- --check
cargo clippy --locked --manifest-path framework/Cargo.toml --workspace --all-targets --all-features -- -D warnings
cargo test --locked --manifest-path framework/Cargo.toml --workspace --all-targets --all-features
cargo test --locked --manifest-path framework/Cargo.toml --workspace --doc --all-features
cargo doc --locked --manifest-path framework/Cargo.toml --workspace --no-deps --all-features
cargo audit
cargo audit --file framework/Cargo.lock
```

Set `RUSTDOCFLAGS` to `-D warnings` for documentation commands. Install `cargo-audit` with `cargo install cargo-audit --locked`; audits require access to the RustSec advisory database.

Run the test commands with `cargo +1.89.0` to check the minimum supported toolchain. CI runs stable checks on Linux, macOS and Windows, with separate MSRV and security audit jobs on Linux.

On Linux, install `sqlite3`, `gzip` and `bzip2`, then run the external database tests:

```sh
cargo test --locked --test database -- --ignored
```
