use crate::files::write_atomically;
use crate::validation::Stored;
use anyhow::{ensure, Context, Result};
use fitment_report::ValidationReport;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppSettings {
    pub refdb_path: String,
    pub severity: String,
    pub threads: Option<usize>,
    pub suppress_path: Option<String>,
    // Retain legacy preferences on upgrade. A check never saves file history.
    pub last_aces_file: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            refdb_path: String::new(),
            severity: "all".into(),
            threads: None,
            suppress_path: None,
            last_aces_file: None,
        }
    }
}

impl AppSettings {
    pub fn references(&self) -> Option<PathBuf> {
        (!self.refdb_path.trim().is_empty()).then(|| PathBuf::from(&self.refdb_path))
    }

    // Preserve the Tauri store envelope used by earlier releases. Refuse
    // to overwrite damaged preferences when the user checks a file.
    fn document(folder: &Path) -> Result<Value> {
        match std::fs::read(folder.join("settings.json")) {
            Ok(data) => {
                let doc: Value =
                    serde_json::from_slice(&data).context("Cannot read saved preferences.")?;
                ensure!(doc.is_object(), "Preferences must be a JSON object.");
                Ok(doc)
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::json!({})),
            Err(err) => Err(err.into()),
        }
    }

    pub fn load(folder: &Path) -> Result<Self> {
        let doc = Self::document(folder)?;
        doc.get("settings")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .context("Cannot read Fitment settings.")
            .map(Option::unwrap_or_default)
    }

    pub fn save(&self, folder: &Path) -> Result<()> {
        fitment_app::parse_severity(&self.severity)?;
        ensure!(
            !matches!(self.threads, Some(0 | 257..)),
            "Use between 1 and 256 worker threads or leave this blank."
        );
        let mut doc = Self::document(folder)?;
        if let Some(existing) = doc.get("settings") {
            serde_json::from_value::<Self>(existing.clone())
                .context("Cannot overwrite damaged preferences.")?;
        } else {
            doc["settings"] = serde_json::json!({});
        }
        let value = serde_json::to_value(self)?;
        for (key, field) in value.as_object().context("Invalid preferences")? {
            doc["settings"][key] = field.clone();
        }
        write_atomically(&folder.join("settings.json"), |w| {
            serde_json::to_writer_pretty(w, &doc)?;
            Ok(())
        })
    }
}

pub struct Run {
    pub id: String,
    pub previous: Option<Arc<ValidationReport>>,
    pub cancelled: AtomicBool,
}

#[derive(Default)]
pub struct Runs {
    current: Option<Arc<Run>>,
    complete: Option<Arc<Stored>>,
    retry: Option<Arc<ValidationReport>>,
}

impl Runs {
    pub fn start(&mut self, id: &str, compare: bool) -> Result<Arc<Run>> {
        ensure!(
            self.current.is_none(),
            "A check is in progress. Cancel it first."
        );
        let last = self.complete.take();
        self.retry = if compare {
            last.map(|saved| Arc::clone(&saved.review.report))
                .or_else(|| self.retry.take())
        } else {
            None
        };
        let run = Arc::new(Run {
            id: id.to_owned(),
            previous: self.retry.clone(),
            cancelled: AtomicBool::new(false),
        });
        self.current = Some(Arc::clone(&run));
        Ok(run)
    }

    pub fn finish(&mut self, run: &Arc<Run>, result: Option<Arc<Stored>>) -> Result<()> {
        ensure!(
            self.current.as_ref().is_some_and(|r| Arc::ptr_eq(run, r)),
            "Check cancelled."
        );
        self.current = None;
        if result.is_some() {
            self.retry = None;
        }
        self.complete = result;
        Ok(())
    }

    pub fn cancel(&mut self, id: &str) {
        if self.current.as_ref().is_some_and(|r| r.id == id) {
            if let Some(run) = self.current.take() {
                run.cancelled.store(true, Ordering::Relaxed);
            }
        }
        // A completion may already have been posted to the webview.
        if self.complete.as_ref().is_some_and(|r| r.id == id) {
            self.complete = None;
        }
    }

    pub fn forget(&mut self) {
        if let Some(run) = self.current.take() {
            run.cancelled.store(true, Ordering::Relaxed);
        }
        self.complete = None;
        self.retry = None;
    }

    pub fn get(&self, id: &str) -> Result<Arc<Stored>> {
        self.complete
            .as_ref()
            .filter(|r| r.id == id)
            .cloned()
            .context("This report is no longer available. Check the catalog again.")
    }
}

#[derive(Default)]
pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub runs: Mutex<Runs>,
    pub diff: Mutex<Option<Arc<fitment_core::DiffResult>>>,
    pub clipboard: Mutex<Option<arboard::Clipboard>>,
    pub reference_update: Mutex<()>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrading_and_restarting_preserves_the_reference_set_and_legacy_preferences() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        std::fs::write(&file, r#"{"other":23,"settings":{"refdb_path":"original.duckdb","severity":"error","last_aces_file":"old.xml","custom":"keep"}}"#).unwrap();
        let mut upgraded = AppSettings::load(folder.path()).unwrap();
        assert_eq!(upgraded.refdb_path, "original.duckdb");
        assert_eq!(upgraded.severity, "error");
        upgraded.threads = Some(3);
        upgraded.save(folder.path()).unwrap();
        assert_eq!(AppSettings::load(folder.path()).unwrap(), upgraded);
        let data = AppSettings::document(folder.path()).unwrap();
        assert_eq!(data["other"], 23);
        assert_eq!(data["settings"]["custom"], "keep");
        std::fs::write(&file, "broken").unwrap();
        assert!(upgraded.save(folder.path()).is_err());
        assert_eq!(std::fs::read_to_string(file).unwrap(), "broken");
    }
}
