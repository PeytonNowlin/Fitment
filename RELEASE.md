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

GitHub Actions is currently disabled (see [`.github/workflows/release.yml`](.github/workflows/release.yml) for the preserved-but-paused workflow). Until it is re-enabled:

1. Tag locally and push: `git tag v0.1.0 && git push origin v0.1.0`.
2. Build artifacts locally for each target with `cargo dist build --artifacts=local --target=…` and attach them to the GitHub release manually (or invoke the `Release` workflow from the Actions tab via `workflow_dispatch` once billing is restored).
3. When billing is fixed, restore the tag trigger in `release.yml` to resume automated builds.

## Post-release

- Verify `fitment info` from a release binary
- Run validation against a real ACES file with imported AutoCare reference data
