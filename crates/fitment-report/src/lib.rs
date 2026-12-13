//! Output formatters for Fitment validation results.

mod handoff;
pub use handoff::{advice, copy_issue, reference_detail, write_csv, Advice};
mod human;
mod json;
mod sarif;

pub use human::{format_human, write_human};
pub use json::{format_json, format_ndjson};
pub use sarif::format_sarif;

use fitment_core::diff::DiffResult;
use fitment_core::finding::Finding;
use fitment_core::ValidationSummary;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Human,
    Csv,
    Json,
    Ndjson,
    Sarif,
}

impl OutputFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "csv" => Some(Self::Csv),
            "human" => Some(Self::Human),
            "json" => Some(Self::Json),
            "ndjson" => Some(Self::Ndjson),
            "sarif" => Some(Self::Sarif),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub coverage: fitment_core::Coverage,
    pub tool: String,
    pub version: String,
    pub aces_version: String,
    pub file: String,
    pub app_count: usize,
    pub finding_count: usize,
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<ValidationSummary>,
}

pub fn format_validation(
    format: OutputFormat,
    report: &ValidationReport,
) -> anyhow::Result<String> {
    if format == OutputFormat::Human {
        return Ok(format_human(report));
    }
    let mut bytes = Vec::new();
    write_validation(format, report, &mut bytes)?;
    Ok(String::from_utf8(bytes)?)
}

/// Write directly to the caller's destination. Use a buffered sink for files.
/// Plain text is safe to redirect. Interactive terminals can opt into color
/// with `write_human`.
pub fn write_validation(
    format: OutputFormat,
    report: &ValidationReport,
    mut out: impl std::io::Write,
) -> anyhow::Result<()> {
    match format {
        OutputFormat::Csv => write_csv(report, out)?,
        OutputFormat::Human => write_human(report, out, false)?,
        OutputFormat::Json => serde_json::to_writer_pretty(out, report)?,
        OutputFormat::Ndjson => json::write_ndjson(&report.findings, Some(&report.coverage), out)?,
        OutputFormat::Sarif => out.write_all(format_sarif(report)?.as_bytes())?,
    }
    Ok(())
}

pub fn format_summary_human(summary: &ValidationSummary) -> String {
    crate::human::format_summary(summary)
}

pub fn format_diff_human(diff: &DiffResult) -> String {
    let mut out = String::new();
    for entry in &diff.added {
        out.push_str(&format!(
            "[added] {} part={:?} bv={:?}\n",
            entry.app_id, entry.part, entry.base_vehicle_id
        ));
    }
    for entry in &diff.removed {
        out.push_str(&format!(
            "[removed] {} part={:?} bv={:?}\n",
            entry.app_id, entry.part, entry.base_vehicle_id
        ));
    }
    for entry in &diff.modified {
        out.push_str(&format!(
            "[modified] {} part={:?} bv={:?}\n",
            entry.app_id, entry.part, entry.base_vehicle_id
        ));
    }
    out.push_str(&format!(
        "Summary: {} added, {} removed, {} modified\n",
        diff.added.len(),
        diff.removed.len(),
        diff.modified.len()
    ));
    out
}

pub fn format_diff_json(diff: &DiffResult) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(diff)?)
}
