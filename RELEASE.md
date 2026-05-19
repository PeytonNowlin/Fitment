# Releasing Fitment v0.1.0

## Prerequisites

- Rust stable with `cargo`, `rustfmt`, `clippy`
- crates.io API token (for publishing)
- GitHub repo with Actions enabled

## Pre-release checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p fitment-cli
```

## Publish to crates.io

Publish in dependency order:

```bash
cargo publish -p fitment-refdb
cargo publish -p fitment-core
cargo publish -p fitment-report
cargo publish -p fitment-cli
```

## GitHub release

1. Commit and tag: `git tag v0.1.0 && git push origin v0.1.0`
2. The `release.yml` workflow builds binaries for Linux, macOS (Intel + ARM), and Windows via `cargo-dist`.

## Post-release

- Verify `fitment info` from a release binary
- Run validation against a real ACES file with imported AutoCare reference data
