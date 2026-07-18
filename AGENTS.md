# Agent conventions (Fitment)

## Project layout

- `crates/fitment-core` — parser, model, validation checks, diff
- `crates/fitment-refdb` — DuckDB schema, ASCII importers, queries
- `crates/fitment-report` — human, JSON, SARIF formatters
- `crates/fitment-cli` — `fitment` binary
- `crates/fitment-app` — shared orchestration for CLI and desktop
- `crates/fitment-desktop` — Tauri 2 + Svelte desktop UI (`src-tauri/` Rust crate)
- `xtask` — fixture generation and local quality gate
- `fixtures/` — synthetic test ACES XML and mini refdb ASCII
- `schemas/` — vendored ACES 4.2 XSD (reference only for v0.1 subset validator)

## Local quality gate (required before push)

GitHub Actions is intentionally **not** the primary CI (cost). Run the local suite instead:

```bash
cargo run -p xtask -- check
```

That runs:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --exclude fitment-desktop --all-targets -- -D warnings
cargo test --workspace --exclude fitment-desktop
```

Other useful commands:

```bash
cargo build --workspace
cargo run -p xtask -- generate-fixtures
```

Workflows under `.github/workflows/` remain on `workflow_dispatch` only (optional manual runs). Do not rely on them for day-to-day validation.

## Rules

- ACES 4.2 only for v0.1.
- No AutoCare reference data in the repo.
- Stable rule IDs: `FIT001`–`FIT099` in `fitment_core::rule`.
- New checks implement `Check` trait and register in `pipeline`.
- Do not add libxml2; XSD validation is a focused subset in `fitment-core::schema`.

## Output formats

Changing JSON or SARIF shape requires updating `docs/sarif.md`, snapshot tests, and the rule help URIs.
