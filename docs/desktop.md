# Fitment desktop

The **Fitment** desktop app is a Tauri 2 + Svelte UI for interactive ACES 4.2 validation. It calls the same Rust libraries as the `fitment` CLI (`fitment-app`, `fitment-core`, `fitment-refdb`, `fitment-report`) in-process — no subprocess.

## Prerequisites

- Rust toolchain (see root `rust-version` in `Cargo.toml`)
- Node.js 20+ and npm (for the webview frontend)
- AutoCare ASCII drops and a built refdb (see [refdb.md](refdb.md)) — not bundled with the app

## Development

```bash
cd crates/fitment-desktop
npm install
npm run tauri dev
```

`tauri dev` starts the Vite dev server on port 1420 and opens the native window. Rust changes rebuild automatically.

To build only the frontend:

```bash
npm run build
```

To produce a release bundle (`.app` on macOS, `.msi`/`.exe` on Windows):

```bash
npm run tauri build
```

The Rust crate lives at `crates/fitment-desktop/src-tauri/`. If `dist/` is missing, `build.rs` writes a stub `index.html` so `cargo check -p fitment-desktop` works without npm; always run `npm run build` before shipping a UI build.

## Workflow

| View | Purpose |
|------|---------|
| **Settings** | Refdb path, default severity (`error` recommended), threads, suppressions file; refdb metadata |
| **Reference data** | Import VCdb / PCdb / Qdb ASCII folders into your DuckDB refdb |
| **Validate** | Pick an ACES XML file, run validation, view per-rule summary |
| **Findings** | Filter and paginate findings (500 rows per page); export JSON, SARIF, or NDJSON |
| **Diff** | Compare two ACES files (added / removed / modified) |
| **Suppressions** | Edit `.fitment-ignore` and re-validate with suppressions enabled in Settings |

Settings persist via the Tauri store plugin under the app data directory.

## Scope

The desktop UI implements **Fitment rules FIT001–FIT008** only (not ACESinspector XSD parity). Use the CLI for CI and automation.

## CI

GitHub Actions workflows are checked in but temporarily disabled (see [`.github/workflows/ci.yml`](../.github/workflows/ci.yml)). When re-enabled, the `desktop` job runs on macOS and Windows: `npm ci`, `npm run build`, and `cargo build --release -p fitment-desktop`. Release tags will again attach desktop artifacts via the `release.yml` Tauri build step.

Until then, validate locally with `cargo fmt --all -- --check`, `cargo clippy --workspace --exclude fitment-desktop --all-targets -- -D warnings`, and `cargo test --workspace --exclude fitment-desktop` before opening a PR.
