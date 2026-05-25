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

pub const SUPPORTED_ACES_VERSIONS: &[&str] = &["4.0", "4.1", "4.2"];
pub const CANONICAL_ACES_VERSION: &str = "4.2";

pub fn validate_document(file: &str, doc: &AcesDocument) -> Vec<Finding> {
    let mut findings = Vec::new();

    let version = doc
        .aces_version
        .as_deref()
        .or(doc.header.aces_version.as_deref());
    let header_loc = Location {
        file: file.to_string(),
        line: Some(1),
        column: None,
        app_id: None,
        byte_offset: None,
    };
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
                header_loc,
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
                header_loc,
            ));
        }
    }

    for app in &doc.apps {
        findings.extend(validate_app(file, app));
    }

    findings
}

fn validate_app(file: &str, app: &App) -> Vec<Finding> {
    let mut findings = Vec::new();
    let loc = || app_location(file, app);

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
