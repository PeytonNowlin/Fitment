use crate::import::ascii::{find_table_file, READ_CSV_OPTS};
use crate::{Dataset, RefDb};
use anyhow::Result;
use duckdb::Connection;
use std::path::Path;

pub fn import_pcdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    super::replace(db, Dataset::Pcdb, dir, |conn| {
        import_part_types(conn, &find_table_file(dir, "Parts.txt")?)?;
        import_positions(conn, &find_table_file(dir, "Positions.txt")?)?;
        import_part_type_position(conn, &find_table_file(dir, "CodeMaster.txt")?)?;
        Ok(())
    })
}

fn import_part_types(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM part_type", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO part_type (part_type_id, part_type_name)
            SELECT
                CAST("PartTerminologyID" AS INTEGER),
                "PartTerminologyName"
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_positions(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM position", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO position (position_id)
            SELECT CAST("PositionID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}

fn import_part_type_position(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM part_type_position", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO part_type_position (part_type_id, position_id)
            SELECT DISTINCT
                CAST("PartTerminologyID" AS INTEGER),
                CAST("PositionID" AS INTEGER)
            FROM read_csv(?, {READ_CSV_OPTS})
            WHERE "PartTerminologyID" IS NOT NULL AND "PositionID" IS NOT NULL
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}
