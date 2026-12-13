# Legacy SARIF export

**Compatibility notice** — The desktop SARIF option and `fitment validate --format sarif` produce the original Fitment JSON format. It declares version 2.1.0 but uses snake_case field names that fail the [OASIS SARIF 2.1.0 schema](https://docs.oasis-open.org/sarif/sarif/v2.1.0/os/schemas/sarif-schema-2.1.0.json). Existing integrations can continue reading those names. Use `--format json --summary` for new integrations until a standards-compliant export is available.

## Field mapping

| Finding | Legacy output |
| --- | --- |
| Source file | `physical_location.artifact_location.uri` |
| Line and column | `physical_location.region.start_line` and `start_column` |
| Original byte position | `physical_location.region.byte_offset` |
| Application ID | `logical_locations[].name` as `App/{id}` |
| Rule | `rule_id` and `tool.driver.rules[].id` |
| Severity | `level` as `error`, `warning` or `note` |
| Explanation | `message.text` |

Each rule includes a `help_uri` pointing to its [rule guidance](cli.md#rule-ids). Paths and diagnostic text may identify local files or suppliers. Review the report before sharing it.

## Coverage

The run's `properties.coverage` identifies the selected mode, input ACES version,
rules version, checked and skipped rule IDs, and counts hidden by suppression
or severity. A fail-fast run sets `stopped_early` and lists only FIT001 as checked.
The original CLI format retains its snake_case keys for existing consumers.

## Catalog differences

The separate `diff --format json` command describes added, removed and modified applications. Only modified entries include `changed_fields`. A difference is independent of a validation finding and has no SARIF rule or severity. See [comparison matching](cli.md#compare-two-exports).
