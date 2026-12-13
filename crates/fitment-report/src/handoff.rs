//! Supplier-facing text is built from selected fields. Do not forward parser
//! diagnostics, source paths, raw XML, warehouse records or arbitrary details.
use crate::ValidationReport;
use fitment_core::{Coverage, Finding, RuleId};
use serde::Serialize;
use std::io::Write;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Advice {
    pub title: &'static str,
    pub reason: &'static str,
    pub action: &'static str,
    pub owner: &'static str,
}

pub fn advice(finding: &Finding) -> Advice {
    let msg = finding.message.as_str();
    let supplier = "Catalog supplier";
    let editor = "Catalog editor";
    let recipient = "Catalog recipient";
    let (title, reason, action, owner) = match finding.rule_id.0.as_str() {
        RuleId::FIT002 => (
            "Duplicate application",
            "Two records describe the same part and fitment.",
            "Compare both applications. If they describe the same fit, keep one record and export again.",
            editor,
        ),
        RuleId::FIT003 => (
            "Possible overlap",
            "The same part may be listed twice for some vehicles. Different qualifiers can make both records valid.",
            "Compare both records, including their vehicle options and qualifiers. Narrow the broader application only if they overlap.",
            editor,
        ),
        RuleId::FIT004 if msg.contains("quantities") => (
            "Different quantities",
            "Two records describe the same fitment with different quantities.",
            "Confirm how many are needed for this position. Correct the quantity or add the missing vehicle distinction.",
            supplier,
        ),
        RuleId::FIT004 => (
            "Different fitment notes",
            "The same fitment has more than one note or quantity.",
            "Compare the instructions on both records. Clarify which vehicles each record covers.",
            editor,
        ),
        RuleId::FIT005 => (
            "Vehicle ID not found",
            "The base vehicle is absent from this VCdb release.",
            "Check the reference date first. If it matches, ask the supplier to confirm the vehicle and re-export.",
            supplier,
        ),
        RuleId::FIT006 => (
            "Vehicle options don’t match",
            "The selected vehicle and its supported options do not occur together in this VCdb release.",
            "Verify the release and check that the listed options apply to the same vehicle configuration.",
            supplier,
        ),
        RuleId::FIT007 if msg.starts_with("Position") => (
            "Position doesn’t match part",
            "The position is unknown or is not paired with this part type in PCdb.",
            "Confirm the release and choose a position allowed for this part type.",
            editor,
        ),
        RuleId::FIT007 => (
            "Part type not found",
            "The part type is absent from this PCdb release.",
            "Check the release and select the correct part type before exporting again.",
            editor,
        ),
        RuleId::FIT008 => (
            "Qualifier ID not found",
            "The qualifier is absent from this Qdb release.",
            "Check the release and confirm the qualifier that describes the fitment restriction.",
            editor,
        ),
        _ if msg == "App requires BaseVehicle" => (
            "Missing vehicle",
            "This application doesn’t say which vehicle the part fits.",
            "Select the intended vehicle in your catalog system, then export the file again.",
            editor,
        ),
        _ if msg == "App requires non-empty Part" => (
            "Missing part number",
            "This application has no part number.",
            "Enter the supplier’s part number for this application and export the file again.",
            editor,
        ),
        _ if msg == "App requires PartType" => (
            "Missing part type",
            "The application does not identify the kind of part.",
            "Select a part type in the catalog system and export the file again.",
            editor,
        ),
        _ if msg.contains("release differs") => (
            "Reference dates differ",
            "The catalog and the local data were published on different dates. Some ID findings may be caused by this difference.",
            "Match the reference releases to the catalog, then check again before changing any IDs.",
            recipient,
        ),
        _ if msg.contains("RecordCount") => (
            "Record count doesn’t match",
            "The number of applications in the file does not agree with the catalog footer.",
            "Ask for a complete export and check that its record count is accurate.",
            supplier,
        ),
        _ if msg.starts_with("ACES version") || msg.starts_with("<ACES version") => (
            "Check the ACES version",
            "The declared version is missing, inconsistent or different from the 4.2 rules used here.",
            "Confirm the export version. Request ACES 4.2 for the closest match to these checks.",
            supplier,
        ),
        _ if msg.ends_with(" is repeated") => (
            "Repeated field",
            "The same field appears more than once in this application. Its intended value is unclear.",
            "Check the field named in the issue and export one intended value for the application.",
            editor,
        ),
        _ if msg.ends_with(" needs a positive numeric ID") => (
            "Invalid ID format",
            "One of the catalog fields has a blank, zero or nonnumeric ID.",
            "Enter a positive numeric ID for the field named in this issue, then export again.",
            editor,
        ),
        _ if msg.contains("requires id attribute") => (
            "Missing application ID",
            "This record has no ID to distinguish it from the other applications.",
            "Assign a unique application ID in the source catalog and export again.",
            supplier,
        ),
        _ if msg.contains("no applications") => (
            "Empty catalog",
            "There are no application records to check.",
            "Ask the supplier to include vehicle applications in the export.",
            supplier,
        ),
        _ if msg.contains("missing <Company>") => (
            "Missing company",
            "The catalog does not name the company that issued it.",
            "Fill in the company in the export header.",
            supplier,
        ),
        _ if msg.contains("missing <TransferDate>") => (
            "Missing transfer date",
            "The catalog header has no transfer date.",
            "Add the transfer date to the export header.",
            supplier,
        ),
        _ if msg.starts_with("Unexpected") => (
            "Unrecognized catalog field",
            "Fitment cannot interpret this field. The file may use an extension or an unsupported field.",
            "Ask the supplier to confirm the field against the export version. See technical details for its name.",
            supplier,
        ),
        _ if msg.starts_with("Invalid App action") => (
            "Unknown application action",
            "The record doesn’t specify a recognized type of change.",
            "Check whether this record is an addition, deletion or modification and export it again.",
            supplier,
        ),
        _ => (
            "Check the catalog structure",
            "A field in this record is missing, repeated or cannot be read.",
            "Review the field in technical details and correct it in the source catalog before exporting again.",
            supplier,
        ),
    };
    Advice {
        title,
        reason,
        action,
        owner,
    }
}

fn single_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn reference_detail(f: &Finding) -> String {
    match f.rule_id.0.as_str() {
        RuleId::FIT005 | RuleId::FIT006 | RuleId::FIT007 | RuleId::FIT008 => f.message.clone(),
        RuleId::FIT001
            if f.message.contains("release differs")
                || f.message.ends_with(" is repeated")
                || f.message.ends_with(" needs a positive numeric ID") =>
        {
            f.message.clone()
        }
        _ => String::new(),
    }
}

pub fn copy_issue(f: &Finding, coverage: &Coverage) -> String {
    let guide = advice(f);
    let mut lines = vec![guide.title.to_string()];
    let mut where_to = Vec::new();
    if let Some(part) = f.part() {
        where_to.push(format!("Part {}", single_line(part)));
    }
    if let Some(id) = f.location.app_id.as_deref().filter(|s| !s.is_empty()) {
        where_to.push(format!("Application {}", single_line(id)));
    }
    if let Some(related) = f.related_app() {
        where_to.push(format!("Related application {}", single_line(related)));
    }
    if let Some(line) = f.location.line {
        where_to.push(format!("Line {line}"));
    }
    if !where_to.is_empty() {
        lines.push(where_to.join(" · "));
    }
    lines.push(guide.reason.into());
    let details = reference_detail(f);
    if !details.is_empty() {
        lines.push(details);
    }
    lines.push(guide.action.into());
    lines.push(format!(
        "{} check · {}",
        coverage.mode.label(),
        coverage.description()
    ));
    lines.join("\n")
}

/// Quote every column and prevent spreadsheet applications from evaluating
/// catalog values as formulas when the report opens.
fn row(mut output: impl Write, values: &[&str]) -> std::io::Result<()> {
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            output.write_all(b",")?;
        }
        let cell = single_line(value);
        let guard = if cell
            .trim_start_matches(['\u{feff}', ' '])
            .starts_with(['=', '+', '-', '@'])
        {
            "'"
        } else {
            ""
        };
        write!(output, "\"{}{}\"", guard, cell.replace('"', "\"\""))?;
    }
    output.write_all(b"\r\n")
}

pub fn write_csv(report: &ValidationReport, mut output: impl Write) -> std::io::Result<()> {
    row(
        &mut output,
        &[
            "Severity",
            "Issue",
            "Part",
            "Application",
            "Related application",
            "Line",
            "Why it matters",
            "Reference detail",
            "Next step",
            "Who can fix it",
            "Rule",
            "Mode",
            "Input ACES",
            "Rules version",
            "Checked",
            "Skipped",
            "Reference dates",
            "Suppressed",
            "Hidden by severity",
        ],
    )?;
    let cov = &report.coverage;
    let checked = cov.checked.join(" ");
    let skipped = cov.skipped.join(" ");
    let dates = cov
        .references
        .iter()
        .map(|d| {
            format!(
                "{} catalog {} / local {} ({})",
                d.label,
                d.catalog.as_deref().unwrap_or("unknown"),
                d.release.as_deref().unwrap_or("unknown"),
                d.status
            )
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let suppressed = cov.suppressed.to_string();
    let filtered = cov.filtered.to_string();
    let metadata = [
        cov.mode.label(),
        cov.input_version.as_deref().unwrap_or("unknown"),
        &cov.rules_version,
        &checked,
        &skipped,
        &dates,
        &suppressed,
        &filtered,
    ];
    if report.findings.is_empty() {
        let mut values = vec![
            "",
            "No findings to display",
            "",
            "",
            "",
            "",
            cov.description(),
            "",
            "",
            "",
            "",
        ];
        values.extend(metadata);
        row(&mut output, &values)?;
    }
    for f in &report.findings {
        let guide = advice(f);
        let line = f.location.line.map(|n| n.to_string()).unwrap_or_default();
        let severity = f.severity.to_string();
        let details = reference_detail(f);
        let mut values = vec![
            severity.as_str(),
            guide.title,
            f.part().unwrap_or_default(),
            f.location.app_id.as_deref().unwrap_or_default(),
            f.related_app().unwrap_or_default(),
            &line,
            guide.reason,
            &details,
            guide.action,
            guide.owner,
            &f.rule_id.0,
        ];
        values.extend(metadata);
        row(&mut output, &values)?;
    }
    Ok(())
}
