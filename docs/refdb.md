# Reference database

Fitment stores AutoCare VCdb, PCdb, and Qdb data in a local DuckDB file. **Fitment does not redistribute reference data.** Obtain ASCII drops from AutoCare and import them locally.

## AutoCare ASCII layout (supported)

Point `import-*` at the **extracted drop folder** (e.g. `AutoCare_VCdb_NA_LDMDHDPS_enUS_ASCII_20260129/`). Fitment discovers files by name, including dated prefixes such as `20260129_BaseVehicle.txt`.

### VCdb

| File | Purpose |
|------|---------|
| `*BaseVehicle.txt` | Base vehicles |
| `*Vehicle.txt` | Vehicle IDs, submodel, region |
| `*EngineConfig.txt` | Engine attribute combinations |
| `*VehicleToEngineConfig.txt` | Links vehicles to engine configs |
| `*VehicleToTransmission.txt` | Optional; transmission validation |

### PCdb

| File | Purpose |
|------|---------|
| `Parts.txt` | Part terminology (part types) |
| `Positions.txt` | Position lookup |
| `CodeMaster.txt` | Part terminology ↔ position pairs |

### Qdb

| File | Purpose |
|------|---------|
| `Qualifier.txt` | Qualifiers |

Imports use DuckDB `read_csv` for speed on full drops.

## Building a database

```bash
REFDB="$HOME/fitment-refdb.duckdb"
VCDB="/path/to/AutoCare_VCdb_NA_..._ASCII_YYYYMMDD"
PCDB="/path/to/AutoCare_PCdb_enUS_ASCII_YYYYMMDD"
QDB="/path/to/AutoCare_Qdb_enUS_ASCII_YYYYMMDD"

rm -f "$REFDB"
fitment import-vcdb "$VCDB" --to "$REFDB"
fitment import-pcdb "$PCDB" --to "$REFDB"
fitment import-qdb  "$QDB"  --to "$REFDB"
fitment info --refdb "$REFDB"
```

Keep `REFDB` and ASCII folders **outside** the git repository.

## Schema version

The `meta` table records `schema_version` (currently `2`) and import paths.

## Mini fixtures

Tests use synthetic data under `fixtures/refdb-mini/`. Regenerate ACES XML fixtures with:

```bash
cargo run -p xtask -- generate-fixtures
```
