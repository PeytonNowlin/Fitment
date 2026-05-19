# SARIF output

`fitment validate --format sarif` emits [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) for CI systems (GitHub Code Scanning, Azure DevOps, etc.).

## Mapping

| Finding field | SARIF |
|---------------|-------|
| `location.file` | `artifactLocation.uri` |
| `location.line` | `region.startLine` |
| `location.column` | `region.startColumn` |
| `location.byte_offset` | `region.byteOffset` |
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

## Stability

The SARIF envelope and rule IDs are stable for v0.1. Adding fields is non-breaking; renaming rule IDs is breaking and requires a major version bump.
