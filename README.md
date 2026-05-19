# Fitment

**Fitment** is a fast, cross-platform, open-source ACES validator for the automotive aftermarket. It validates ACES 4.2 catalog exports against structural rules and AutoCare reference data (VCdb, PCdb, Qdb), with output formats built for modern CI and PIM workflows.

## Features (v0.1)

- Streaming ACES 4.2 XML parser
- Structural / XSD-subset validation
- Duplicate, overlap, and CNC overlap detection
- VCdb, PCdb, and Qdb reference validation (via DuckDB)
- Net-change diff between two ACES files
- Human, JSON, NDJSON, and SARIF 2.1.0 output
- Suppression via `.fitment-ignore`
- Cross-platform static binary (Linux, macOS, Windows)

## Quick start

```bash
# Build from source
cargo install --path crates/fitment-cli

# Import AutoCare ASCII reference data (member credentials required)
fitment import-vcdb /path/to/vcdb_ascii --to fitment-refdb.duckdb
fitment import-pcdb /path/to/pcdb_ascii --to fitment-refdb.duckdb
fitment import-qdb /path/to/qdb_ascii --to fitment-refdb.duckdb

# Validate an ACES file
fitment validate catalog.xml --refdb fitment-refdb.duckdb

# SARIF for CI / pull request annotations
fitment validate catalog.xml --refdb fitment-refdb.duckdb --format sarif > results.sarif

# Net-change diff
fitment diff old.xml new.xml
```

## Reference data

VCdb, PCdb, and Qdb are **AutoCare Association** member deliverables. Fitment does not redistribute reference data. You must obtain ASCII drops from AutoCare and import them locally with `fitment import-*`.

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).

## Roadmap

- HTTP server mode for CI/PIM integration
- Declarative YAML rules engine
- VCdb coverage analytics
- Cross-file brand analysis
- Suggested fixes
- PIES validation
- Desktop GUI (Tauri)

See [docs/architecture.md](docs/architecture.md) for design details.
