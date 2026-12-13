use crate::import::ascii::{find_table_file, READ_CSV_OPTS};
use crate::{Dataset, RefDb};
use anyhow::Result;
use duckdb::Connection;
use std::path::Path;

pub fn import_vcdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    super::replace(db, Dataset::Vcdb, dir, |conn| {
        import_base_vehicle(conn, &find_table_file(dir, "BaseVehicle.txt")?)?;
        import_vehicle(conn, &find_table_file(dir, "Vehicle.txt")?)?;
        import_engine_config(conn, &find_table_file(dir, "EngineConfig.txt")?)?;
        import_vehicle_to_engine_config(conn, &find_table_file(dir, "VehicleToEngineConfig.txt")?)?;
        if let Some(path) = super::ascii::optional_table_file(dir, "VehicleToTransmission.txt")? {
            import_vehicle_to_transmission(conn, &path)?;
        } else {
            conn.execute("DELETE FROM vehicle_to_transmission", [])?;
        }
        crate::equipment::import(conn, dir)
    })
}

fn import_base_vehicle(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM base_vehicle", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO base_vehicle (base_vehicle_id, year_id, make_id, model_id)
            SELECT
                CAST("BaseVehicleID" AS INTEGER),
                CAST("YearID" AS INTEGER),
                CAST("MakeID" AS INTEGER),
                CAST("ModelID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_vehicle(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM vehicle", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO vehicle (vehicle_id, base_vehicle_id, sub_model_id, region_id)
            SELECT
                CAST("VehicleID" AS INTEGER),
                CAST("BaseVehicleID" AS INTEGER),
                CAST("SubmodelID" AS INTEGER),
                CAST("RegionID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_engine_config(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM engine_config", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO engine_config (
                engine_config_id, engine_designation_id, engine_vin_id, valves_id,
                engine_base_id, fuel_type_id, aspiration_id, cylinder_head_type_id,
                engine_version_id
            )
            SELECT
                CAST("EngineConfigID" AS INTEGER),
                CAST("EngineDesignationID" AS INTEGER),
                CAST("EngineVINID" AS INTEGER),
                CAST("ValvesID" AS INTEGER),
                CAST("EngineBaseID" AS INTEGER),
                CAST("FuelTypeID" AS INTEGER),
                CAST("AspirationID" AS INTEGER),
                CAST("CylinderHeadTypeID" AS INTEGER),
                CAST("EngineVersionID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_vehicle_to_engine_config(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM vehicle_to_engine_config", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO vehicle_to_engine_config (vehicle_id, engine_config_id)
            SELECT
                CAST("VehicleID" AS INTEGER),
                CAST("EngineConfigID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_vehicle_to_transmission(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM vehicle_to_transmission", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO vehicle_to_transmission (vehicle_id, transmission_id)
            SELECT
                CAST("VehicleID" AS INTEGER),
                CAST("TransmissionID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}
