# Contributing to Fitment

Thank you for your interest in contributing.

## Getting started

1. Install Rust stable (`rustup default stable`).
2. Clone the repository and run `cargo build --workspace`.
3. Run tests: `cargo test --workspace`.

## Code style

- Run `cargo fmt` before committing.
- Run `cargo clippy --workspace -- -D warnings` and fix all warnings.
- Keep imports at the top of each file.
- Use exhaustive `match` on enums and tagged unions.

## Pull requests

1. Fork and create a feature branch.
2. Add tests for new behavior.
3. Update docs if CLI or output formats change.
4. Ensure CI passes on all platform targets.

## Rule IDs

New validation checks must register a stable rule ID (`FIT###`) in `fitment-core::rule` and document it in `docs/cli.md`.

## Reference data

Do not commit AutoCare VCdb/PCdb/Qdb drops or converted databases. Use synthetic fixtures under `fixtures/refdb-mini/` for tests.
