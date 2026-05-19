use anyhow::Result;
use duckdb::Connection;

pub const SCHEMA_VERSION: &str = "1";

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
            region_id INTEGER,
            engine_base_id INTEGER,
            engine_vin_id INTEGER,
            engine_designation_id INTEGER,
            engine_version_id INTEGER,
            fuel_type_id INTEGER,
            transmission_id INTEGER,
            transmission_control_type_id INTEGER,
            transmission_num_speeds_id INTEGER,
            body_type_id INTEGER,
            body_num_doors_id INTEGER,
            drive_type_id INTEGER,
            brake_type_id INTEGER,
            brake_system_id INTEGER,
            steering_type_id INTEGER,
            steering_system_id INTEGER,
            bed_type_id INTEGER,
            bed_length_id INTEGER,
            wheel_base_id INTEGER,
            front_brake_type_id INTEGER,
            rear_brake_type_id INTEGER,
            mfr_body_code_id INTEGER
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
