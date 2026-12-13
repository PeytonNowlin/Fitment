use crate::import::ascii::{find_table_file, READ_CSV_OPTS};
use crate::{Dataset, RefDb};
use anyhow::Result;
use duckdb::Connection;
use std::path::Path;

pub fn import_qdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    super::replace(db, Dataset::Qdb, dir, |conn| {
        import_qualifiers(conn, &find_table_file(dir, "Qualifier.txt")?)?;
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
            FROM read_csv(?, {READ_CSV_OPTS})
            "#
        ),
        [path_str.as_ref()],
    )?;
    Ok(())
}
