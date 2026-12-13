pub mod ascii;
mod pcdb;
mod qdb;
mod vcdb;

pub use pcdb::import_pcdb;
pub use qdb::import_qdb;
pub use vcdb::import_vcdb;

use crate::{setup::date_in_name, Dataset, RefDb};
use anyhow::{ensure, Result};
use duckdb::Connection;
use std::path::Path;

/// CLI imports can update an existing file. A malformed table must not leave
/// the previous complete set half-replaced, even across multiple DELETEs.
fn replace(
    db: &RefDb,
    kind: Dataset,
    dir: &Path,
    import: impl FnOnce(&Connection) -> Result<()>,
) -> Result<()> {
    let primary = ascii::find_table_file(dir, kind.files()[0])?;
    let release = [primary.as_path(), dir]
        .iter()
        .filter_map(|p| p.file_name())
        .find_map(|s| date_in_name(&s.to_string_lossy()))
        .unwrap_or_default();
    db.with_conn(|conn| {
        let tx = conn.unchecked_transaction()?;
        import(&tx)?;
        {
            let mut stmt = tx.prepare(kind.usable())?;
            let mut rows = stmt.query([])?;
            ensure!(
                rows.next()?.is_some(),
                "No usable {} rows or mappings were found.",
                kind.label()
            );
        }
        for (suffix, value) in [
            ("imported", dir.display().to_string()),
            ("release", release),
        ] {
            tx.execute(
                "INSERT OR REPLACE INTO meta (key,value) VALUES (?,?)",
                [format!("{}_{suffix}", kind.key()), value],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}
