# Architecture

Fitment is a Cargo workspace with four crates and a small `xtask` helper.

```mermaid
flowchart LR
    Xml["ACES 4.2 XML"] --> Parser["fitment-core parser"]
    Parser --> Apps["Vec App"]
    Apps --> Pipeline["pipeline + rayon"]
    RefDb[("fitment-refdb DuckDB")] --> Pipeline
    Pipeline --> Findings["Vec Finding"]
    Findings --> Report["fitment-report"]
    Report --> Out["stdout"]

    Ascii["AutoCare ASCII"] --> Import["import-vcdb/pcdb/qdb"]
    Import --> RefDb
```

## fitment-core

- **parser** — streaming `quick-xml` reader; builds `AcesDocument` with `App` records and source locations.
- **schema** — ACES 4.2 structural checks (no libxml2).
- **checks** — `Check` trait; duplicate, overlap, CNC overlap, and optional refdb-backed rules.
- **pipeline** — runs schema validation then parallel checks; applies suppressions and severity filter.
- **diff** — identity-key set diff for `fitment diff`.

## fitment-refdb

- DuckDB embedded (`bundled` feature).
- Tables: `base_vehicle`, `vehicle`, `part_type`, `part_type_position`, `qualifier`, `meta`.
- ASCII importers read pipe-delimited files with a header row.

## fitment-report

Formatters: human (color), JSON document, NDJSON lines, SARIF 2.1.0.

## fitment-cli

Clap front-end; exit code 1 on error-level findings.

## Extension points (post v0.1)

- New checks: implement `Check`, register in `pipeline`, assign `RuleId`.
- HTTP server: reuse `run_validation` behind an Axum handler.
- YAML rules: load config and wrap or replace built-in checks.
- PIES: separate parser/model; share report crate and CLI structure.

## Threading

Checks run in parallel via `rayon` over the check list (not per-app). Parser is single-threaded streaming.

## Licensing

Engine is MIT OR Apache-2.0. AutoCare reference data remains user-supplied under AutoCare membership terms.
