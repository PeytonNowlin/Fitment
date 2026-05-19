use crate::ValidationReport;
use fitment_core::severity::Severity;
use owo_colors::OwoColorize;

pub fn format_human(report: &ValidationReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} v{} — ACES {}\n",
        report.tool.bold(),
        report.version,
        report.aces_version
    ));
    out.push_str(&format!(
        "File: {} ({} apps)\n\n",
        report.file, report.app_count
    ));

    if report.findings.is_empty() {
        out.push_str(&"No findings.".green().to_string());
        out.push('\n');
        return out;
    }

    for f in &report.findings {
        let sev = match f.severity {
            Severity::Error => "error".red().to_string(),
            Severity::Warning => "warning".yellow().to_string(),
            Severity::Info => "info".blue().to_string(),
        };
        let loc = match (f.location.line, f.location.app_id.as_ref()) {
            (Some(line), Some(app)) => format!("line {line}, app {app}"),
            (Some(line), None) => format!("line {line}"),
            (_, Some(app)) => format!("app {app}"),
            _ => String::new(),
        };
        out.push_str(&format!(
            "{} {} {} — {}\n",
            sev,
            f.rule_id.0.bold(),
            loc.dimmed(),
            f.message
        ));
    }

    let errors = report
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let warnings = report
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Warning)
        .count();
    out.push_str(&format!(
        "\n{} errors, {} warnings ({} total)\n",
        errors, warnings, report.finding_count
    ));
    out
}
