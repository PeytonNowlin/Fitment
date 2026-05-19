//! DuckDB-backed reference database for VCdb, PCdb, and Qdb.

mod import;
mod lookup;
mod query;
mod schema;

pub use import::{import_pcdb, import_qdb, import_vcdb};
pub use lookup::RefDbLookup;
pub use schema::init_schema;

use anyhow::{Context, Result};
use duckdb::Connection;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

/// Thread-safe handle to an on-disk or in-memory reference database.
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

    pub fn basevehicle_exists(&self, id: u32) -> Result<bool> {
        self.with_conn(|conn| query::basevehicle_exists(conn, id))
    }

    pub fn valid_vehicle_combo(
        &self,
        base_vehicle_id: u32,
        attrs: &BTreeMap<&str, Option<u32>>,
    ) -> Result<bool> {
        self.with_conn(|conn| query::valid_vehicle_combo(conn, base_vehicle_id, attrs))
    }

    pub fn part_type_exists(&self, id: u32) -> Result<bool> {
        self.with_conn(|conn| query::part_type_exists(conn, id))
    }

    pub fn position_valid_for_part_type(
        &self,
        part_type_id: u32,
        position_id: u32,
    ) -> Result<bool> {
        self.with_conn(|conn| query::position_valid_for_part_type(conn, part_type_id, position_id))
    }

    pub fn qualifier_exists(&self, id: u32) -> Result<bool> {
        self.with_conn(|conn| query::qualifier_exists(conn, id))
    }

    pub fn meta(&self) -> Result<BTreeMap<String, String>> {
        self.with_conn(query::read_meta)
    }

    /// Load all reference IDs and valid vehicle combos into memory for fast validation.
    pub fn load_lookup(&self) -> Result<RefDbLookup> {
        self.with_conn(lookup::load_lookup)
    }
}
