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
    let mut dates = std::collections::BTreeSet::new();
    let extra = crate::equipment::files().filter(|_| kind == Dataset::Vcdb);
    for table in kind.files().iter().copied().chain(extra) {
        if let Some(date) = ascii::optional_table_file(dir, table)?
            .and_then(|p| date_in_name(&p.file_name()?.to_string_lossy()))
        {
            dates.insert(date);
        }
    }
    ensure!(
        dates.len() <= 1,
        "{} contains tables from different releases.",
        kind.label()
    );
    let release = dates
        .pop_first()
        .or_else(|| date_in_name(&dir.file_name()?.to_string_lossy()))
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
        kind.verify_links(&tx)?;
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
