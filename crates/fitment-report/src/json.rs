use crate::ValidationReport;
use fitment_core::finding::Finding;

pub fn format_json(report: &ValidationReport) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

pub fn format_ndjson(findings: &[Finding]) -> anyhow::Result<String> {
    ndjson(findings, None)
}

pub(crate) fn ndjson(
    findings: &[Finding],
    coverage: Option<&fitment_core::Coverage>,
) -> anyhow::Result<String> {
    #[derive(serde::Serialize)]
    struct Row<'a> {
        #[serde(flatten)]
        finding: &'a Finding,
        #[serde(skip_serializing_if = "Option::is_none")]
        coverage: Option<&'a fitment_core::Coverage>,
    }
    let mut out = String::new();
    for f in findings {
        out.push_str(&serde_json::to_string(&Row {
            finding: f,
            coverage,
        })?);
        out.push('\n');
    }
    Ok(out)
}
