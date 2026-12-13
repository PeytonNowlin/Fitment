# SARIF output

`fitment validate --format sarif` emits [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) for CI systems (GitHub Code Scanning, Azure DevOps, etc.).

## Mapping

| Finding field | SARIF |
|---------------|-------|
| `location.file` | `artifactLocation.uri` |
| `location.line` | `region.startLine` (1-based line) |
| `location.column` | `region.startColumn` (1-based offset within the line) |
| `location.byte_offset` | `region.byteOffset` (absolute byte position) |
| `location.app_id` | `logicalLocations[].name` (`App/{id}`) |
| `rule_id` | `ruleId` and `tool.driver.rules[].id` |
| `severity` | `level` (`error`, `warning`, `note`) |
| `message` | `message.text` |

## Tool metadata

- `tool.driver.name`: `Fitment`
- `tool.driver.version`: crate version
- `tool.driver.informationUri`: project repository
- Each rule includes `helpUri` pointing to `docs/cli.md#fit00N`

## GitHub Actions example

```yaml
- name: Validate ACES
  run: fitment validate catalog.xml --refdb refdb.duckdb --format sarif > results.sarif

- name: Upload SARIF
  uses: github/codeql-action/upload-sarif@v3
  with:
    sarif_file: results.sarif
```

## Single-line ACES files

Most ACES exporters write the document on one line. In that case every finding
will have `region.startLine: 1` and a very large `region.startColumn` (the
offset into the one line, not into the file). Use `region.byteOffset` for
navigation; the line/column fields are kept for SARIF schema conformance only.

## Stability

The SARIF envelope and rule IDs are stable for v0.1. Adding fields is non-breaking; renaming rule IDs is breaking and requires a major version bump.

## Coverage

The run's `properties.coverage` identifies the selected mode, input ACES version,
rules version, checked and skipped rule IDs, and counts hidden by suppression
or severity. A fail-fast run sets `stopped_early` and lists only FIT001 as checked.
The original CLI format retains its snake_case keys for existing consumers.

## Catalog differences

The separate `diff --format json` command describes added, removed and modified applications. Only modified entries include `changed_fields`. A difference is independent of a validation finding and has no SARIF rule or severity. See [comparison matching](cli.md#compare-two-exports).
