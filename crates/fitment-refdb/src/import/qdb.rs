use crate::RefDb;
use anyhow::{Context, Result};
use duckdb::Connection;
use std::fs;
use std::path::Path;

/// Import Qdb ASCII tables from a directory.
///
/// Expected file: `Qualifier.txt` (qualifier_id|text)
pub fn import_qdb(db: &RefDb, dir: impl AsRef<Path>) -> Result<()> {
    let dir = dir.as_ref();
    db.with_conn(|conn| {
        let path = dir.join("Qualifier.txt");
        if !path.exists() {
            anyhow::bail!(
                "Qdb directory must contain Qualifier.txt ({})",
                dir.display()
            );
        }
        import_qualifiers(conn, &path)?;
        set_meta(conn, "qdb_imported", &dir.display().to_string())?;
        Ok(())
    })
}

fn import_qualifiers(conn: &Connection, path: &Path) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    conn.execute("DELETE FROM qualifier", [])?;
    for line in content.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        if cols.is_empty() {
            continue;
        }
        let id: u32 = cols[0].parse().context("qualifier_id")?;
        let text = cols.get(1).map(|s| s.to_string());
        conn.execute(
            "INSERT INTO qualifier (qualifier_id, qualifier_text) VALUES (?, ?)",
            duckdb::params![id, text],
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
