# Agent conventions (Fitment)

## Project layout

- `crates/fitment-core` — parser, model, validation checks, diff
- `crates/fitment-refdb` — DuckDB schema, ASCII importers, queries
- `crates/fitment-report` — human, JSON, SARIF formatters
- `crates/fitment-cli` — `fitment` binary
- `crates/fitment-app` — shared orchestration for CLI and desktop
- `crates/fitment-desktop` — Tauri 2 + Svelte desktop UI (`src-tauri/` Rust crate)
- `xtask` — fixture generation
- `fixtures/` — synthetic test ACES XML and mini refdb ASCII
- `schemas/` — vendored ACES 4.2 XSD (reference only for v0.1 subset validator)

## Commands

```bash
cargo build --workspace
cargo test --workspace --exclude fitment-desktop
cargo fmt --all
cargo clippy --workspace --exclude fitment-desktop -- -D warnings
cargo run -p xtask -- generate-fixtures
```

GitHub Actions is temporarily disabled (see `.github/workflows/ci.yml` and `release.yml` — both kept on `workflow_dispatch` only). Run the commands above locally before pushing; restore the `on: push / pull_request / tags` triggers when billing is fixed.

## Rules

- ACES 4.2 only for v0.1.
- No AutoCare reference data in the repo.
- Stable rule IDs: `FIT001`–`FIT099` in `fitment_core::rule`.
- New checks implement `Check` trait and register in `pipeline`.
- Do not add libxml2; XSD validation is a focused subset in `fitment-core::schema`.

## Output formats

Changing JSON or SARIF shape requires updating `docs/sarif.md`, snapshot tests, and the rule help URIs.
