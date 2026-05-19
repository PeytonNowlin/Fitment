use crate::ValidationReport;
use fitment_core::finding::Finding;

pub fn format_json(report: &ValidationReport) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

pub fn format_ndjson(findings: &[Finding]) -> anyhow::Result<String> {
    let mut out = String::new();
    for f in findings {
        out.push_str(&serde_json::to_string(f)?);
        out.push('\n');
    }
    Ok(out)
}
