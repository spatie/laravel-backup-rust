---
title: Installation & setup
weight: 2
---

Use Rust stable with rustfmt and Clippy. The minimum supported compiler is 1.89. The workspace uses edition 2024. Bundled SQLite needs a C compiler; no PHP, Node, external database, or credentials are needed.

From the repository root:

```sh
cargo install --locked cargo-audit --version 0.23.0
cargo build --locked --workspace
./scripts/check
cargo run --locked --bin standin-artisan -- health:check
```

This is unpublished code. In another local package, add `spatie-laravel-contracts` as a path dependency pointing to `crates/contracts`. Add `spatie-laravel-standin` only to the test application or development dependencies. Do not add the stand-in to package domain code.

The lockfile records the tested dependency graph. The `rust-toolchain.toml` file installs rustfmt and Clippy when rustup selects the toolchain. Install MSRV separately with `rustup toolchain install 1.89.0 --profile minimal` when testing it.

The check script runs `cargo audit` against RustSec advisories. It requires network access to update the advisory database and fails if the audit tool is missing or the audit fails.

On an orb with a C compiler, run `./.agents/setup` to install a missing Rust toolchain, install `cargo-audit`, and fetch locked dependencies. It can be rerun.

The [GitHub Actions workflow](../.github/workflows/quality.yml) runs Linux, Windows, macOS, MSRV, and dependency audit checks. This repository is private; publishing the crates or making the repository public requires separate approval.
