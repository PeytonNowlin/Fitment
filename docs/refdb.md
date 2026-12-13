# Reference database

Fitment stores AutoCare VCdb, PCdb, and Qdb data in a local DuckDB file. **Fitment does not redistribute reference data.** Obtain ASCII drops from AutoCare and import them locally.

## Connect data in the desktop app

Choose **Reference data**, then select all three ASCII ZIP downloads together or
add extracted folders. Each selection should contain one dataset. Fitment
identifies tables inside nested folders, checks their headers and first rows,
and ignores unrelated files. Import validates the complete set locally before
making it active. The wizard reads stored and Deflate ZIP entries, up to 2 GiB per
table, 10,000 entries per selection and six nested folder levels.

A replacement reuses unchanged datasets only when you choose to keep them.
The original downloads stay untouched. A failed import leaves the previous
set intact. Disconnecting forgets the saved selection without deleting data.

Enhanced needs usable vehicle and engine mappings, part and position pairs
and qualifiers. A version in a dated table name takes priority over the
download name. Unknown and different releases are displayed separately.
Fitment checks the links between vehicles, engines, part types and positions when importing or reopening a set. A missing link stops Enhanced before it can produce misleading catalog errors. This detects broken relationships. It cannot establish whether a correctly linked release covers every market or vehicle in a catalog.

![Reference data setup with synthetic downloads, a date marked unknown and all three required datasets ready](images/reference-data.png)

An unknown release date leaves the version comparison unverified. Check the dates shown before running Enhanced. **Replace** updates an individual dataset while keeping the entries marked **Saved**. **Disconnect** removes the link in settings. It leaves the database and source downloads in place.

## AutoCare ASCII layout (supported)

Point `import-*` at the **extracted drop folder** (e.g. `AutoCare_VCdb_NA_LDMDHDPS_enUS_ASCII_20260129/`). Fitment recognizes filenames regardless of case, including dated prefixes such as `20260129_BaseVehicle.txt`. Both `YYYYMMDD` and `YYYY-MM-DD` are supported. The importer rejects mixed table dates within a dataset.

### VCdb

| File | Purpose |
|------|---------|
| `*BaseVehicle.txt` | Base vehicles |
| `*Vehicle.txt` | Vehicle IDs, submodel, region |
| `*EngineConfig.txt` | Engine attribute combinations |
| `*VehicleToEngineConfig.txt` | Links vehicles to engine configs |

Include the corresponding files below for catalogs with these options. A required link and its configuration table must come from the same release. If a field is missing from the saved data, **Replace** Vehicles with the complete download. Older schema 2 databases still work for the fields they contain.

| Catalog options | Additional VCdb files |
| --- | --- |
| Drive type | `VehicleToDriveType.txt` |
| Wheelbase | `VehicleToWheelBase.txt` |
| Manufacturer body code | `VehicleToMfrBodyCode.txt` |
| Body type and door count | `VehicleToBodyStyleConfig.txt` and `BodyStyleConfig.txt` |
| Bed type and length | `VehicleToBedConfig.txt` and `BedConfig.txt` |
| Front and rear brake types, brake system | `VehicleToBrakeConfig.txt` and `BrakeConfig.txt` |
| Steering type and system | `VehicleToSteeringConfig.txt` and `SteeringConfig.txt` |
| Transmission ID | `VehicleToTransmission.txt` |
| Transmission control and speed count | `VehicleToTransmission.txt`, `Transmission.txt` and `TransmissionBase.txt` |

For example, a vehicle may be listed with two doors on one body style and four on another. Fitment checks the body style and door count together. If the door count column has no usable values, the check stops and explains how to update the data.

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

fitment import-vcdb "$VCDB" --to "$REFDB"
fitment import-pcdb "$PCDB" --to "$REFDB"
fitment import-qdb  "$QDB"  --to "$REFDB"
fitment info --refdb "$REFDB"
```

Keep `REFDB` and ASCII folders **outside** the git repository.

## Schema version

The `meta` table records `schema_version` (currently `2`) and dataset metadata. The desktop records release dates when available and omits temporary extraction paths.

## Mini fixtures

Tests use synthetic data under `fixtures/refdb-mini/`. Regenerate ACES XML fixtures with:

```bash
cargo run -p xtask -- generate-fixtures
```
