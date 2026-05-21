use fitment_core::ValidationSummary;
use fitment_report::ValidationReport;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

pub const STORE_PATH: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub refdb_path: String,
    pub severity: String,
    pub threads: Option<usize>,
    pub suppress_path: Option<String>,
    pub last_aces_file: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        Self {
            refdb_path: format!("{home}/fitment-refdb.duckdb"),
            severity: "error".into(),
            threads: None,
            suppress_path: None,
            last_aces_file: None,
        }
    }
}

pub struct StoredValidation {
    pub report: ValidationReport,
    pub summary: ValidationSummary,
}

pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub last_validation: Mutex<Option<StoredValidation>>,
    pub last_diff_json: Mutex<Option<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: Mutex::new(AppSettings::default()),
            last_validation: Mutex::new(None),
            last_diff_json: Mutex::new(None),
        }
    }
}

pub fn path_buf(s: impl AsRef<str>) -> PathBuf {
    PathBuf::from(s.as_ref())
}
