//! Focused ACES 4.2 structural validator (XSD subset).
//!
//! Full XSD validation via libxml2 is intentionally deferred; this module
//! enforces the constructs Fitment relies on for downstream checks.

use crate::finding::{Finding, Location};
use crate::model::{AcesDocument, App};
use crate::rule::RuleId;
use crate::severity::Severity;

pub fn validate_document(file: &str, doc: &AcesDocument) -> Vec<Finding> {
    let mut findings = Vec::new();

    let version = doc
        .aces_version
        .as_deref()
        .or(doc.header.aces_version.as_deref());
    if version != Some("4.2") {
        findings.push(Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            format!("ACES version must be 4.2, got {:?}", version),
            Location {
                file: file.to_string(),
                line: Some(1),
                column: None,
                app_id: None,
                byte_offset: None,
            },
        ));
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
