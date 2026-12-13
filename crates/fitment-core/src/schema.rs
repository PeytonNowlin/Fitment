//! Focused ACES structural validator (XSD subset).
//!
//! Full XSD validation via libxml2 is intentionally deferred; this module
//! enforces the constructs Fitment relies on for downstream checks.
//!
//! Fitment rules were authored against **ACES 4.2** but the structural
//! constructs they depend on (BaseVehicle, PartType, Part, Qualifier, App
//! action codes) are identical in 4.0 and 4.1, so those versions are
//! accepted with a warning.

use crate::finding::{Finding, Location};
use crate::model::{AcesDocument, App};
use crate::rule::RuleId;
use crate::severity::Severity;
use std::collections::BTreeMap;

pub const SUPPORTED_ACES_VERSIONS: &[&str] = &["4.0", "4.1", "4.2"];
pub const CANONICAL_ACES_VERSION: &str = "4.2";

pub fn validate_document(file: &str, doc: &AcesDocument) -> Vec<Finding> {
    let mut findings = validate_envelope(file, doc, doc.apps.len());
    findings.extend(validate_batch(file, doc));
    findings
}

pub(crate) fn validate_envelope(file: &str, doc: &AcesDocument, app_count: usize) -> Vec<Finding> {
    let mut findings = Vec::new();

    let version = doc
        .aces_version
        .as_deref()
        .or(doc.header.aces_version.as_deref());
    let header_loc = header_location(file);
    match version {
        Some(v) if v == CANONICAL_ACES_VERSION => {}
        Some(v) if SUPPORTED_ACES_VERSIONS.contains(&v) => {
            findings.push(Finding::new(
                RuleId::xsd_structure(),
                Severity::Warning,
                format!(
                    "ACES version {v} is accepted but Fitment rules were authored for {CANONICAL_ACES_VERSION}; \
                     attribute combinations new in {CANONICAL_ACES_VERSION} may not be present"
                ),
                header_loc.clone(),
            ));
        }
        other => {
            findings.push(Finding::new(
                RuleId::xsd_structure(),
                Severity::Error,
                format!(
                    "ACES version {:?} is not supported; expected one of {:?}",
                    other, SUPPORTED_ACES_VERSIONS
                ),
                header_loc.clone(),
            ));
        }
    }

    if let (Some(root), Some(header)) = (&doc.aces_version, &doc.header.aces_version) {
        if root != header {
            findings.push(Finding::new(
                RuleId::xsd_structure(),
                Severity::Warning,
                format!(
                    "<ACES version=\"{root}\"> does not match <Header><ACESVersion>{header}</ACESVersion>"
                ),
                header_loc.clone(),
            ));
        }
    }

    if app_count == 0 {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "The catalog contains no applications. Export a file that includes vehicle fitment.",
            header_loc.clone(),
        ));
    }
    if doc.header.company.as_deref().unwrap_or("").is_empty() {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Warning,
            "Header is missing <Company>".to_string(),
            header_loc.clone(),
        ));
    }
    if doc.header.transfer_date.as_deref().unwrap_or("").is_empty() {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Warning,
            "Header is missing <TransferDate>".to_string(),
            header_loc.clone(),
        ));
    }

    if let Some(footer_count) = doc.footer.record_count {
        let actual = app_count as u32;
        if footer_count != actual {
            findings.push(Finding::new(
                RuleId::xsd_structure(),
                Severity::Warning,
                format!(
                    "Footer RecordCount ({footer_count}) does not match parsed App count ({actual})"
                ),
                header_loc,
            ));
        }
    }

    findings
}

pub(crate) fn validate_batch(file: &str, doc: &AcesDocument) -> Vec<Finding> {
    let mut findings = Vec::new();
    for warning in &doc.parse_warnings {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Warning,
            warning.message.clone(),
            Location {
                file: file.to_string(),
                line: Some(warning.line),
                column: Some(warning.column),
                app_id: warning.app_id.clone(),
                byte_offset: Some(warning.byte_offset),
            },
        ));
    }

    for app in &doc.apps {
        findings.extend(validate_app(file, app));
    }

    findings
}

pub fn validate_refdb_versions(
    file: &str,
    doc: &AcesDocument,
    meta: &BTreeMap<String, String>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let loc = header_location(file);

    check_refdb_date(
        &mut findings,
        &loc,
        "VcdbVersionDate",
        doc.header.vcdb_version_date.as_deref(),
        meta.get("vcdb_imported").map(String::as_str),
    );
    check_refdb_date(
        &mut findings,
        &loc,
        "PcdbVersionDate",
        doc.header.pcdb_version_date.as_deref(),
        meta.get("pcdb_imported").map(String::as_str),
    );
    check_refdb_date(
        &mut findings,
        &loc,
        "QdbVersionDate",
        doc.header.qdb_version_date.as_deref(),
        meta.get("qdb_imported").map(String::as_str),
    );

    findings
}

fn check_refdb_date(
    findings: &mut Vec<Finding>,
    loc: &Location,
    header_field: &str,
    header_date: Option<&str>,
    import_path: Option<&str>,
) {
    let Some(header_date) = header_date.filter(|s| !s.is_empty()) else {
        return;
    };
    let Some(import_path) = import_path else {
        return;
    };
    let Some(import_date) = extract_date_from_path(import_path) else {
        return;
    };
    if normalize_date(header_date) != normalize_date(&import_date) {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Warning,
            format!(
                "Header {header_field} ({header_date}) does not match imported refdb date ({import_date})"
            ),
            loc.clone(),
        ));
    }
}

fn normalize_date(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn extract_date_from_path(path: &str) -> Option<String> {
    for segment in path.split(|c: char| !c.is_ascii_digit()) {
        if segment.len() == 8 && segment.chars().all(|c| c.is_ascii_digit()) {
            return Some(segment.to_string());
        }
    }
    None
}

fn header_location(file: &str) -> Location {
    Location {
        file: file.to_string(),
        line: Some(1),
        column: None,
        app_id: None,
        byte_offset: None,
    }
}

fn validate_app(file: &str, app: &App) -> Vec<Finding> {
    let mut findings = Vec::new();
    let loc = || app_location(file, app);

    for message in &app.invalid_fields {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            message,
            loc(),
        ));
    }
    if app.app_id.is_empty() {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "App element requires id attribute".to_string(),
            loc(),
        ));
    }

    if app.base_vehicle_id.is_none() {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "App requires BaseVehicle".to_string(),
            loc(),
        ));
    }

    if app.part_type_id.is_none() {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "App requires PartType".to_string(),
            loc(),
        ));
    }

    let part_missing = app
        .part
        .as_ref()
        .map(|p| p.trim().is_empty())
        .unwrap_or(true);
    if part_missing {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "App requires non-empty Part".to_string(),
            loc(),
        ));
    }

    if let Some(action) = &app.action {
        if !matches!(action.as_str(), "A" | "D" | "M") {
            findings.push(Finding::new(
                RuleId::xsd_structure(),
                Severity::Error,
                format!("Invalid App action '{action}', expected A, D, or M"),
                loc(),
            ));
        }
    }

    findings
}

fn app_location(file: &str, app: &App) -> Location {
    Location {
        file: file.to_string(),
        line: Some(app.location.line),
        column: Some(app.location.column),
        app_id: Some(app.app_id.clone()),
        byte_offset: Some(app.location.byte_offset),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_date_strips_separators() {
        assert_eq!(normalize_date("2026-01-29"), "20260129");
        assert_eq!(normalize_date("20260129"), "20260129");
    }

    #[test]
    fn extract_date_from_autocare_path() {
        let path = "/data/AutoCare_VCdb_NA_LDMDHDPS_enUS_ASCII_20260129";
        assert_eq!(extract_date_from_path(path), Some("20260129".into()));
    }
}
