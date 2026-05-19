# Reference database

Fitment stores AutoCare VCdb, PCdb, and Qdb data in a local DuckDB file. **Fitment does not redistribute reference data.** Obtain ASCII drops from the AutoCare Association and import them locally.

## Building a database

```bash
fitment import-vcdb ~/autocare/vcdb_2026_05 --to fitment-refdb.duckdb
fitment import-pcdb ~/autocare/pcdb_2026_05 --to fitment-refdb.duckdb
fitment import-qdb  ~/autocare/qdb_2026_05  --to fitment-refdb.duckdb
```

Imports append/replace tables in the same file. Run all three imports against one `--to` path for full validation.

## Expected ASCII files

### VCdb

| File | Columns (pipe-delimited) |
|------|--------------------------|
| `BaseVehicle.txt` | `base_vehicle_id`, `year_id`, `make_id`, `model_id` |
| `Vehicle.txt` (optional) | `vehicle_id`, `base_vehicle_id`, attribute columns… |

Without `Vehicle.txt`, attribute combination checks (`FIT006`) only verify that specified attributes are present on at least one vehicle row when vehicle data exists.

### PCdb

| File | Columns |
|------|---------|
| `PartTypes.txt` or `Parts.txt` | `part_type_id`, `part_type_name` |
| `PartTypePosition.txt` | `part_type_id`, `position_id` |

### Qdb

| File | Columns |
|------|---------|
| `Qualifier.txt` | `qualifier_id`, `qualifier_text` |

Column order may differ from production AutoCare files; adjust importers when wiring real drops.

## Schema version

The `meta` table records `schema_version` (currently `1`) and import paths (`vcdb_imported`, etc.).

## Mini fixtures

Tests use synthetic data under `fixtures/refdb-mini/`. Regenerate ACES fixtures with:

```bash
cargo run -p xtask -- generate-fixtures
```
