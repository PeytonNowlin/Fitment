use crate::import::ascii::{find_table_file, READ_CSV_OPTS};
use crate::RefDb;
use anyhow::Result;
use duckdb::Connection;
use std::path::Path;

/// Import Qdb ASCII tables from an AutoCare drop directory.
pub fn import_qdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    db.with_conn(|conn| {
        import_qualifiers(conn, &find_table_file(dir, "Qualifier.txt")?)?;
        set_meta(conn, "qdb_imported", &dir.display().to_string())?;
        Ok(())
    })
}

fn import_qualifiers(conn: &Connection, path: &Path) -> Result<()> {
    let path_str = path.to_string_lossy();
    conn.execute("DELETE FROM qualifier", [])?;
    conn.execute(
        &format!(
            r#"
            INSERT INTO qualifier (qualifier_id, qualifier_text)
            SELECT
                CAST("QualifierID" AS INTEGER),
                "QualifierText"
            FROM read_csv('{path_str}', {READ_CSV_OPTS})
            "#
        ),
        [],
    )?;
    Ok(())
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)",
        [key, value],
    )?;
    Ok(())
}
