pub mod review;

use anyhow::{bail, Context, Result};
use fitment_core::diff::{diff_apps, DiffResult};
use fitment_core::finding::Finding;
use fitment_core::parser;
use fitment_core::pipeline::{
    run_validation_with_progress, Progress, ValidationOptions, ValidationResult,
};
use fitment_core::severity::Severity;
use fitment_core::suppress;
use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
use fitment_report::{format_diff_json, format_validation, OutputFormat, ValidationReport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ACES_VERSION: &str = "4.2";
pub const TOOL_NAME: &str = "Fitment";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidateParams {
    #[serde(default)]
    pub mode: fitment_core::Mode,
    pub file: PathBuf,
    pub refdb: Option<PathBuf>,
    pub severity: String,
    pub suppress: Option<PathBuf>,
    pub threads: Option<usize>,
    pub fail_fast: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPaths {
    pub refdb: PathBuf,
    pub vcdb_dir: Option<PathBuf>,
    pub pcdb_dir: Option<PathBuf>,
    pub qdb_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RefdbStats {
    pub meta: BTreeMap<String, String>,
    pub base_vehicles: Option<u64>,
    pub part_types: Option<u64>,
    pub qualifiers: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FindingsPage {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub items: Vec<Finding>,
}

pub fn parse_severity(s: &str) -> Result<Severity> {
    match s.to_lowercase().as_str() {
        "error" => Ok(Severity::Error),
        "warning" => Ok(Severity::Warning),
        "info" => Ok(Severity::Info),
        "all" => Ok(Severity::Info),
        other => bail!("unknown severity '{other}', use error|warning|info|all"),
    }
}

pub fn validate(params: ValidateParams) -> Result<ValidationResult> {
    validate_with_progress(params, |_| Ok(()))
}

pub fn validate_with_progress(
    params: ValidateParams,
    progress: impl FnMut(Progress) -> Result<()>,
) -> Result<ValidationResult> {
    let threshold = parse_severity(&params.severity)?;
    let suppressions = if let Some(path) = &params.suppress {
        suppress::load_suppressions(path)?
    } else {
        Vec::new()
    };
    let refdb_handle = match params.mode {
        fitment_core::Mode::Basic => None,
        fitment_core::Mode::Enhanced => {
            let path = params.refdb.as_ref().context("Enhanced requires Vehicles (VCdb), Parts (PCdb) and Qualifiers (Qdb). Set up Enhanced or run Basic instead.")?;
            Some(Arc::new(RefDb::open_read_only(path)?))
        }
    };
    run_validation_with_progress(
        &params.file,
        ValidationOptions {
            severity_threshold: threshold,
            suppressions,
            refdb: refdb_handle,
            threads: params.threads,
            fail_fast: params.fail_fast,
        },
        progress,
    )
}

pub fn build_report(
    file: &Path,
    result: ValidationResult,
    include_summary: bool,
) -> ValidationReport {
    ValidationReport {
        coverage: result.coverage,
        tool: TOOL_NAME.to_string(),
        version: VERSION.to_string(),
        aces_version: ACES_VERSION.to_string(),
        file: file.display().to_string(),
        app_count: result.app_count,
        finding_count: result.findings.len(),
        findings: result.findings,
        summary: if include_summary {
            Some(result.summary)
        } else {
            None
        },
    }
}

pub fn format_report(report: &ValidationReport, format: OutputFormat) -> Result<String> {
    format_validation(format, report)
}

pub fn page_findings(
    findings: &[Finding],
    offset: usize,
    limit: usize,
    rule_id: Option<&str>,
    app_id: Option<&str>,
    message_contains: Option<&str>,
) -> FindingsPage {
    let filtered: Vec<&Finding> = findings
        .iter()
        .filter(|f| {
            if let Some(rule) = rule_id {
                if f.rule_id.0 != rule {
                    return false;
                }
            }
            if let Some(app) = app_id {
                match &f.location.app_id {
                    Some(id) if id == app => {}
                    _ => return false,
                }
            }
            if let Some(needle) = message_contains {
                if !f.message.to_lowercase().contains(&needle.to_lowercase()) {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let items = filtered
        .into_iter()
        .skip(offset)
        .take(limit)
        .cloned()
        .collect();

    FindingsPage {
        total,
        offset,
        limit,
        items,
    }
}

pub fn diff_files(old: PathBuf, new: PathBuf) -> Result<DiffResult> {
    let old_doc = parser::parse_file(&old)?;
    let new_doc = parser::parse_file(&new)?;
    Ok(diff_apps(&old_doc.apps, &new_doc.apps))
}

pub fn format_diff(diff: &DiffResult) -> Result<String> {
    format_diff_json(diff)
}

pub fn import_refdb(paths: ImportPaths) -> Result<()> {
    let db = RefDb::open(&paths.refdb)?;
    if let Some(dir) = paths.vcdb_dir {
        import_vcdb(&db, dir)?;
    }
    if let Some(dir) = paths.pcdb_dir {
        import_pcdb(&db, dir)?;
    }
    if let Some(dir) = paths.qdb_dir {
        import_qdb(&db, dir)?;
    }
    Ok(())
}

pub fn refdb_stats(path: &Path) -> Result<RefdbStats> {
    let db = RefDb::open_read_only(path)?;
    let meta = db.meta()?;
    let base_vehicles = db.count_table("base_vehicle").ok();
    let part_types = db.count_table("part_type").ok();
    let qualifiers = db.count_table("qualifier").ok();
    Ok(RefdbStats {
        meta,
        base_vehicles,
        part_types,
        qualifiers,
    })
}

pub fn load_suppressions_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

pub fn save_suppressions_text(path: &Path, content: &str) -> Result<()> {
    suppress::parse_suppressions(content)?;
    std::fs::write(path, content).with_context(|| format!("writing {}", path.display()))
}
