use crate::ValidationReport;
use fitment_core::finding::Location;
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

    let coverage = &report.coverage;
    out.push_str(&format!(
        "{} · input ACES {} · rules {}\n{}\n",
        coverage.mode.label(),
        coverage.input_version.as_deref().unwrap_or("unknown"),
        coverage.rules_version,
        coverage.description()
    ));
    for reference in &coverage.references {
        out.push_str(&format!(
            "{} · catalog {} · local {} ({})\n",
            reference.label,
            reference.catalog.as_deref().unwrap_or("unknown"),
            reference.release.as_deref().unwrap_or("unknown"),
            reference.status
        ));
    }
    if coverage.suppressed + coverage.filtered > 0 {
        out.push_str(&format!(
            "{} suppressed, {} hidden by severity\n",
            coverage.suppressed, coverage.filtered
        ));
    }
    if report.findings.is_empty() {
        out.push_str(&"No findings to display.".green().to_string());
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
        let loc = format_location(&f.location);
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

/// Render a [`Location`] for human-eyed output.
///
/// ACES files are routinely exported as a single line of XML, in which case
/// `line == 1` is structural noise and the absolute `byte_offset` is the only
/// number a reader can navigate to. We prefer `byte N` in that case and fall
/// back to `line:col` for genuinely multi-line documents.
fn format_location(loc: &Location) -> String {
    let position = match (loc.line, loc.column, loc.byte_offset) {
        (Some(1), _, Some(byte)) => Some(format!("byte {byte}")),
        (Some(line), Some(col), _) if line > 1 => Some(format!("line {line}:{col}")),
        (Some(line), None, _) if line > 1 => Some(format!("line {line}")),
        (_, _, Some(byte)) => Some(format!("byte {byte}")),
        (Some(line), _, _) => Some(format!("line {line}")),
        _ => None,
    };
    match (position, loc.app_id.as_ref()) {
        (Some(p), Some(app)) => format!("{p}, app {app}"),
        (Some(p), None) => p,
        (None, Some(app)) => format!("app {app}"),
        (None, None) => String::new(),
    }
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
    if summary.collapsed_overlap_cluster > 0 {
        out.push_str(&format!(
            "  (collapsed {} FIT003/FIT004 findings into the FIT002/FIT004 primary on the same app)\n",
            summary.collapsed_overlap_cluster
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::format_location;
    use fitment_core::finding::Location;

    fn loc(line: Option<u32>, col: Option<u32>, byte: Option<u64>) -> Location {
        Location {
            file: "f.xml".into(),
            line,
            column: col,
            app_id: Some("42".into()),
            byte_offset: byte,
        }
    }

    #[test]
    fn single_line_files_prefer_byte_offset() {
        assert_eq!(
            format_location(&loc(Some(1), Some(850_000), Some(2_500_000))),
            "byte 2500000, app 42"
        );
    }

    #[test]
    fn multi_line_files_use_line_column() {
        assert_eq!(
            format_location(&loc(Some(42), Some(7), Some(1234))),
            "line 42:7, app 42"
        );
    }

    #[test]
    fn falls_back_to_app_only_when_no_position() {
        assert_eq!(format_location(&loc(None, None, None)), "app 42");
    }
}
