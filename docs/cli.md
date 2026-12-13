# CLI reference

## `fitment validate`

Validate an ACES 4.2 XML file.

```bash
fitment validate catalog.xml [--mode basic|enhanced] [--refdb PATH] [--format FORMAT] [--severity LEVEL] [--suppress FILE] [--threads N] [--summary] [--progress] [--fail-fast]
```

| Flag | Default | Description |
|------|---------|-------------|
| `--mode` | Basic | Basic never opens a database. Enhanced requires a complete set of all three datasets. Supplying `--refdb` alone explicitly selects Enhanced. |
| `--refdb` | — | DuckDB reference database (VCdb/PCdb/Qdb) |
| `--format` | `human` | `human`, `csv`, `json`, `ndjson`, or `sarif` |
| `--severity` | `warning` | Minimum severity: `error`, `warning`, `info`, `all` |
| `--suppress` | — | `.fitment-ignore` suppression file |
| `--threads` | — | Rayon thread pool size |
| `--fail-fast` | off | Skip catalog and refdb checks when any error-severity finding exists |
| `--summary` | off | Per-rule finding counts in human and JSON output |
| `--progress` | off | Print stage and application counts to standard error. Report data stays on standard output. |

Use `fitment validate catalog.xml --progress --format ndjson > issues.ndjson` to watch a large run and keep one JSON object per finding. Fitment finishes the checks before writing reports, so a malformed file cannot yield a partial list. An empty NDJSON report has zero lines. In that case a short coverage note goes to standard error. Use JSON for a self-contained report even when the file is clean.

Redirected text reports are plain text. Set `NO_COLOR` to disable color in the terminal. Exit code `1` can indicate either a validation error or a failure to run. For automated use, check for a complete parseable JSON report as well as the exit status. Invalid arguments exit with status `2`.

### Share an issue with a supplier

Run `fitment validate catalog.xml --format csv > review.csv` for the same supplier report available in the desktop app. Each row includes the part and application when known, a related application for pairs, a plain-language explanation, a suggested fix and the checks run or skipped. If there are no visible findings, one row still records coverage, filtering and exclusions.

The CSV omits source paths, raw XML and reference records. Catalog text remains supplier data. Review the file before sharing it. Import part numbers and application IDs as text to keep leading zeros. Use JSON, NDJSON or SARIF only where diagnostic paths and messages are appropriate.

### Exclude reviewed findings

Use `--suppress .fitment-ignore` with one entry per line. `FIT002:app_id=17` hides a duplicate warning only for application 17. `FIT002` hides the rule throughout the file. Blank lines and lines beginning with `#` are ignored. An invalid scope or unknown rule stops the check with the line number so a typo cannot hide every issue of a particular kind. Reports count excluded findings.

## Rule IDs

| ID | Name | Default severity |
|----|------|------------------|
| FIT001 | xsd-structure | error |
| FIT002 | duplicate-app | warning |
| FIT003 | overlap | warning |
| FIT004 | cnc-overlap | warning |
| FIT005 | vcdb-basevehicle | error |
| FIT006 | vcdb-attributes | error |
| FIT007 | pcdb-parttype-position | error |
| FIT008 | qdb-qualifier | error |

<a id="fit001"></a>

### FIT001 — xsd-structure

Structural validation: required elements, `ACESVersion`, `App` action codes, footer `RecordCount` sanity, unknown XML elements/attributes, header consistency, and refdb version-date hints when `--refdb` is set. ACES 4.2 is canonical; 4.0 and 4.1 are accepted with a warning, since Fitment rules were authored against 4.2.

<a id="fit002"></a>

### FIT002 — duplicate-app

The brand, part, action, base vehicle, part type, position, supported vehicle options, qualifiers (including text), quantity and notes match. The application IDs and source locations may differ. Unknown application elements prevent an exact match.

<a id="fit003"></a>

### FIT003 — overlap

Possible overlap between two applications for the same brand, part, action, base vehicle and part type. Distinct explicit positions or vehicle options are disjoint. A missing constraint can overlap a narrower application. Different qualifier IDs or text alone cannot prove a conflict or mutual exclusion. Review both records before changing anything.

<a id="fit004"></a>

### FIT004 — cnc-overlap

The same supported fitment and qualifier scope has different quantities or notes. This flags the difference for review. The meaning of free text is never inferred.

#### Cluster rollup

Fitment reports the most specific comparison per source record (FIT002 > FIT004 > FIT003). The original record ID, line, column and byte offset appear in the finding details. The existing `details.also_triggers` list identifies the broader checks folded into this finding. A single `.fitment-ignore` entry — for example `FIT002:app_id=123` — silences the entire cluster for that app. The collapse count appears in `summary.collapsed_overlap_cluster`.

<a id="fit005"></a>

### FIT005 — vcdb-basevehicle

`BaseVehicleId` must exist in imported VCdb.

<a id="fit006"></a>

### FIT006 — vcdb-attributes

Submodel, region, engine, transmission, drive type, body, doors, wheelbase, bed, brakes and steering must match a common VCdb vehicle. Engine checks cover base, designation, VIN, valves, fuel type, aspiration, cylinder head type and version. Fields within each configuration must match the same row. Different configuration families are linked through vehicle ID. This cannot establish that a manufacturer offered every combination of options on that vehicle.

Enhanced requires the [corresponding vehicle tables](refdb.md#vcdb) for the fields used in the catalog. An unspecified front or rear position on a generic `BrakeType` is ambiguous and stops Enhanced. Use the specific front or rear field when known.

If FIT005 already failed for the same app, FIT006 is not reported (the base vehicle is missing, so attribute validation is skipped).

<a id="fit007"></a>

### FIT007 — pcdb-parttype-position

`PartTypeId` and `PositionId` must exist; position must be valid for the part type.

<a id="fit008"></a>

### FIT008 — qdb-qualifier

`QualifierId` must exist in imported Qdb.

## `fitment diff`

```bash
fitment diff old.xml new.xml [--format human|json]
```

<a id="compare-two-exports"></a>

Fitment groups by part, base vehicle, part type, position and qualifier set. Within each group it matches application IDs before pairing renumbered records. It keeps repeated variants, ignores XML line shifts and reports changes such as quantity, notes and engine options in `changed_fields`. A change to a grouping field appears as a removal and an addition. The comparison covers parsed application fields only. Header edits, formatting and the contents of unsupported extensions are outside its scope.

## Import commands

```bash
fitment import-vcdb /path/to/vcdb_ascii --to fitment-refdb.duckdb
fitment import-pcdb /path/to/pcdb_ascii --to fitment-refdb.duckdb
fitment import-qdb /path/to/qdb_ascii --to fitment-refdb.duckdb
```

## `fitment info`

```bash
fitment info [--refdb PATH]
```

Prints tool version, ACES schema version (4.2), and reference database metadata.

## Location semantics

Every finding carries a `location` object with up to four fields:

| Field | Meaning |
|-------|---------|
| `file` | Path of the validated XML file |
| `line` | 1-based line number, counting LF, CRLF and CR as one line break each |
| `column` | 1-based Unicode code point position within the line, excluding a leading UTF-8 byte order mark |
| `byte_offset` | Zero-based byte position of the `<App ...>` start tag in the original file, including any UTF-8 byte order mark |
| `app_id` | `id` attribute of the enclosing `<App>` |

ACES exporters routinely emit the entire document on a single line. In that case
`line` is always `1`, `column` is the offset into that one line (often in the
hundreds of thousands), and `byte_offset` is the only locator that lets a text
editor jump to the issue. The human formatter prints `byte N` for
single-line files. The [legacy SARIF export](sarif.md) stores the byte
position in `region.byte_offset`.

## Actual coverage

The JSON `coverage` object records the mode, input version, rules version,
checked and skipped rules, and suppression and severity filtering counts.
SARIF includes this information in the run properties. NDJSON retains one
line per finding and adds coverage to each line. For a clean run it writes
no rows and describes the coverage on stderr. Use JSON for a self-contained
record of a clean check.

Basic runs FIT001 through FIT004 on the XML alone. Even if a reference path
is supplied, `--mode basic` never opens it. Enhanced adds FIT005 through FIT008
only when the local set has usable vehicle and engine mappings, part and
position mappings, and qualifiers. A missing or incomplete set fails setup
before a catalog report is produced. No database is created during validation.
