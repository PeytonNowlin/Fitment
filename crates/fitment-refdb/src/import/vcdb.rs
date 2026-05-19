use crate::RefDb;
use anyhow::{Context, Result};
use duckdb::Connection;
use std::fs;
use std::path::Path;

/// Import VCdb ASCII tables from a directory into the reference database.
///
/// Expected files (pipe-delimited, header row):
/// - `BaseVehicle.txt`
/// - `Vehicle.txt` (optional; if absent, attribute validation is limited)
pub fn import_vcdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    db.with_conn(|conn| {
        import_base_vehicle(conn, &dir.join("BaseVehicle.txt"))?;
        let vehicle_path = dir.join("Vehicle.txt");
        if vehicle_path.exists() {
            import_vehicle(conn, &vehicle_path)?;
        }
        set_meta(conn, "vcdb_imported", &dir.display().to_string())?;
        Ok(())
    })
}

fn import_base_vehicle(conn: &Connection, path: &Path) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    conn.execute("DELETE FROM base_vehicle", [])?;
    for line in content.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        if cols.is_empty() {
            continue;
        }
        let id: u32 = cols[0].parse().context("base_vehicle_id")?;
        let year_id: Option<u32> = cols.get(1).and_then(|s| s.parse().ok());
        let make_id: Option<u32> = cols.get(2).and_then(|s| s.parse().ok());
        let model_id: Option<u32> = cols.get(3).and_then(|s| s.parse().ok());
        conn.execute(
            "INSERT INTO base_vehicle (base_vehicle_id, year_id, make_id, model_id) VALUES (?, ?, ?, ?)",
            duckdb::params![id, year_id, make_id, model_id],
        )?;
    }
    Ok(())
}

fn import_vehicle(conn: &Connection, path: &Path) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    conn.execute("DELETE FROM vehicle", [])?;
    for line in content.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        if cols.len() < 2 {
            continue;
        }
        let vehicle_id: u32 = cols[0].parse().context("vehicle_id")?;
        let base_vehicle_id: u32 = cols[1].parse().context("base_vehicle_id")?;
        let opt = |i: usize| -> Option<u32> { cols.get(i).and_then(|s| s.parse().ok()) };
        conn.execute(
            r#"INSERT INTO vehicle (
                vehicle_id, base_vehicle_id, sub_model_id, region_id,
                engine_base_id, engine_vin_id, engine_designation_id, engine_version_id,
                fuel_type_id, transmission_id, transmission_control_type_id,
                transmission_num_speeds_id, body_type_id, body_num_doors_id,
                drive_type_id, brake_type_id, brake_system_id,
                steering_type_id, steering_system_id, bed_type_id, bed_length_id,
                wheel_base_id, front_brake_type_id, rear_brake_type_id, mfr_body_code_id
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
            duckdb::params![
                vehicle_id,
                base_vehicle_id,
                opt(2),
                opt(3),
                opt(4),
                opt(5),
                opt(6),
                opt(7),
                opt(8),
                opt(9),
                opt(10),
                opt(11),
                opt(12),
                opt(13),
                opt(14),
                opt(15),
                opt(16),
                opt(17),
                opt(18),
                opt(19),
                opt(20),
                opt(21),
                opt(22),
                opt(23),
                opt(24),
            ],
        )?;
    }
    Ok(())
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)",
        [key, value],
    )?;
    Ok(())
}
