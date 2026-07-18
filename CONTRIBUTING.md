# Contributing to Fitment

Thank you for your interest in contributing.

## Getting started

1. Install Rust stable (`rustup default stable`).
2. Clone the repository and run `cargo build --workspace`.
3. Run the **local quality gate** (this is the primary check — GitHub Actions is not required):

```bash
cargo run -p xtask -- check
```

That runs `fmt`, `clippy` (excluding the desktop crate), and `test` (excluding the desktop crate).

## Code style

- Format with `cargo fmt --all` before committing.
- Clippy must be clean: `cargo clippy --workspace --exclude fitment-desktop --all-targets -- -D warnings`.
- Keep imports at the top of each file.
- Use exhaustive `match` on enums and tagged unions.

## Pull requests

1. Fork and create a feature branch.
2. Add tests for new behavior (CLI exit codes/formats and fixtures are preferred).
3. Update docs if CLI or output formats change.
4. Ensure `cargo run -p xtask -- check` is green locally before opening or updating a PR.

GitHub CI is disabled for cost reasons (workflows may exist on `workflow_dispatch` only). Maintainers review against the local gate, not cloud CI status.

## Rule IDs

New validation checks must register a stable rule ID (`FIT###`) in `fitment-core::rule` and document it in `docs/cli.md`.

## Reference data

Do not commit AutoCare VCdb/PCdb/Qdb drops or converted databases. Use synthetic fixtures under `fixtures/refdb-mini/` for tests.
