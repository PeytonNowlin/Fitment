use crate::ValidationReport;
use fitment_core::finding::Finding;

pub fn format_json(report: &ValidationReport) -> anyhow::Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

pub fn format_ndjson(findings: &[Finding]) -> anyhow::Result<String> {
    let mut bytes = Vec::new();
    write_ndjson(findings, None, &mut bytes)?;
    Ok(String::from_utf8(bytes)?)
}

pub(crate) fn write_ndjson(
    findings: &[Finding],
    coverage: Option<&fitment_core::Coverage>,
    mut writer: impl std::io::Write,
) -> anyhow::Result<()> {
    #[derive(serde::Serialize)]
    struct Row<'a> {
        #[serde(flatten)]
        finding: &'a Finding,
        #[serde(skip_serializing_if = "Option::is_none")]
        coverage: Option<&'a fitment_core::Coverage>,
    }
    for finding in findings {
        serde_json::to_writer(&mut writer, &Row { finding, coverage })?;
        writer.write_all(b"\n")?;
    }
    Ok(())
}
