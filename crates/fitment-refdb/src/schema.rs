use anyhow::Result;
use duckdb::Connection;

pub const SCHEMA_VERSION: &str = "2";

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS meta (
            key VARCHAR PRIMARY KEY,
            value VARCHAR NOT NULL
        );

        CREATE TABLE IF NOT EXISTS base_vehicle (
            base_vehicle_id INTEGER PRIMARY KEY,
            year_id INTEGER,
            make_id INTEGER,
            model_id INTEGER
        );

        CREATE TABLE IF NOT EXISTS vehicle (
            vehicle_id INTEGER PRIMARY KEY,
            base_vehicle_id INTEGER NOT NULL,
            sub_model_id INTEGER,
            region_id INTEGER
        );

        CREATE TABLE IF NOT EXISTS engine_config (
            engine_config_id INTEGER PRIMARY KEY,
            engine_designation_id INTEGER,
            engine_vin_id INTEGER,
            valves_id INTEGER,
            engine_base_id INTEGER,
            fuel_type_id INTEGER,
            aspiration_id INTEGER,
            cylinder_head_type_id INTEGER,
            engine_version_id INTEGER
        );

        CREATE TABLE IF NOT EXISTS vehicle_to_engine_config (
            vehicle_id INTEGER NOT NULL,
            engine_config_id INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS vehicle_to_transmission (
            vehicle_id INTEGER NOT NULL,
            transmission_id INTEGER NOT NULL
        );

        -- The family-specific meaning of each slot is defined in equipment.rs.
        -- Values in one row belong to the same configuration on the same vehicle.
        CREATE TABLE IF NOT EXISTS vehicle_equipment (
            vehicle_id INTEGER NOT NULL,
            family VARCHAR NOT NULL,
            value_a INTEGER,
            value_b INTEGER,
            value_c INTEGER
        );

        CREATE TABLE IF NOT EXISTS part_type (
            part_type_id INTEGER PRIMARY KEY,
            part_type_name VARCHAR
        );

        CREATE TABLE IF NOT EXISTS part_type_position (
            part_type_id INTEGER NOT NULL,
            position_id INTEGER NOT NULL,
            PRIMARY KEY (part_type_id, position_id)
        );

        CREATE TABLE IF NOT EXISTS position (
            position_id INTEGER PRIMARY KEY
        );

        CREATE TABLE IF NOT EXISTS qualifier (
            qualifier_id INTEGER PRIMARY KEY,
            qualifier_text VARCHAR
        );
        "#,
    )?;

    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', ?)",
        [SCHEMA_VERSION],
    )?;

    Ok(())
}
