use crate::RefDb;
use anyhow::{Context, Result};
use duckdb::Connection;
use std::fs;
use std::path::Path;

/// Import PCdb ASCII tables from a directory.
///
/// Expected files:
/// - `Parts.txt` or `PartTypes.txt` (part_type_id|name)
/// - `PartTypePosition.txt` (part_type_id|position_id)
pub fn import_pcdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    db.with_conn(|conn| {
        let part_types = dir.join("PartTypes.txt");
        let parts = dir.join("Parts.txt");
        if part_types.exists() {
            import_part_types(conn, &part_types)?;
        } else if parts.exists() {
            import_part_types(conn, &parts)?;
        } else {
            anyhow::bail!(
                "PCdb directory must contain PartTypes.txt or Parts.txt ({})",
                dir.display()
            );
        }
        let positions = dir.join("PartTypePosition.txt");
        if positions.exists() {
            import_part_type_position(conn, &positions)?;
        }
        set_meta(conn, "pcdb_imported", &dir.display().to_string())?;
        Ok(())
    })
}

fn import_part_types(conn: &Connection, path: &Path) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    conn.execute("DELETE FROM part_type", [])?;
    for line in content.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        if cols.is_empty() {
            continue;
        }
        let id: u32 = cols[0].parse().context("part_type_id")?;
        let name = cols.get(1).map(|s| s.to_string());
        conn.execute(
            "INSERT INTO part_type (part_type_id, part_type_name) VALUES (?, ?)",
            duckdb::params![id, name],
        )?;
    }
    Ok(())
}

fn import_part_type_position(conn: &Connection, path: &Path) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    conn.execute("DELETE FROM part_type_position", [])?;
    for line in content.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        if cols.len() < 2 {
            continue;
        }
        let part_type_id: u32 = cols[0].parse().context("part_type_id")?;
        let position_id: u32 = cols[1].parse().context("position_id")?;
        conn.execute(
            "INSERT INTO part_type_position (part_type_id, position_id) VALUES (?, ?)",
            duckdb::params![part_type_id, position_id],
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
