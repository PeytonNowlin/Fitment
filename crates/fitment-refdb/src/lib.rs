//! DuckDB-backed reference database for VCdb, PCdb, and Qdb.

mod equipment;
mod import;
mod lookup;
mod query;
mod readiness;
mod schema;
mod setup;
pub use readiness::{Dataset, DatasetInfo};
pub use setup::{inspect_source, install_set, normalize_date, SourceInfo};

pub use import::{import_pcdb, import_qdb, import_vcdb};
pub use lookup::RefDbLookup;
pub use schema::init_schema;

use anyhow::{Context, Result};
use duckdb::Connection;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

pub struct RefDb {
    conn: Mutex<Connection>,
    path: Option<String>,
}

impl RefDb {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let conn =
            Connection::open(path).with_context(|| format!("opening refdb {}", path.display()))?;
        init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path.display().to_string()),
        })
    }

    /// Validation must never create, initialize or migrate the user's database.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        anyhow::ensure!(
            path.is_file(),
            "The saved reference set is missing. Set up Enhanced or run Basic instead."
        );
        let config = duckdb::Config::default()
            .access_mode(duckdb::AccessMode::ReadOnly)?
            .enable_external_access(false)?;
        let conn = Connection::open_with_flags(path, config)
            .context("Cannot read the reference set. Set up Enhanced or run Basic instead.")?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: Some(path.display().to_string()),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("opening in-memory refdb")?;
        init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: None,
        })
    }

    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    pub fn with_conn<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T>,
    {
        let guard = self.conn.lock().map_err(|e| anyhow::anyhow!("{e}"))?;
        f(&guard)
    }

    pub fn valid_vehicle_combo(
        &self,
        base_vehicle_id: u32,
        attrs: &BTreeMap<&str, Option<u32>>,
    ) -> Result<bool> {
        self.with_conn(|conn| query::valid_vehicle_combo(conn, base_vehicle_id, attrs))
    }

    pub fn meta(&self) -> Result<BTreeMap<String, String>> {
        self.with_conn(query::read_meta)
    }

    pub fn load_lookup(&self) -> Result<RefDbLookup> {
        self.with_conn(lookup::load_lookup)
    }

    pub fn count_table(&self, table: &str) -> Result<u64> {
        self.with_conn(|conn| {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                let n: i64 = row.get(0)?;
                return Ok(n as u64);
            }
            Ok(0)
        })
    }
}
