use crate::ValidationReport;
use fitment_core::severity::Severity;
use fitment_core::ValidationSummary;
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
        if let Some(summary) = &report.summary {
            out.push_str(&format_summary(summary));
        }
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
    if let Some(summary) = &report.summary {
        out.push_str(&format_summary(summary));
    }
    out
}

pub fn format_summary(summary: &ValidationSummary) -> String {
    let mut out = String::new();
    out.push_str("\nSummary by rule:\n");
    for (rule, count) in &summary.by_rule {
        let apps = summary.unique_apps_by_rule.get(rule).copied().unwrap_or(0);
        if apps > 0 {
            out.push_str(&format!("  {rule}: {count} findings ({apps} apps)\n"));
        } else {
            out.push_str(&format!("  {rule}: {count} findings\n"));
        }
    }
    if summary.suppressed_fit006 > 0 {
        out.push_str(&format!(
            "  (suppressed {} redundant FIT006 where FIT005 already reported)\n",
            summary.suppressed_fit006
        ));
    }
    out
}
