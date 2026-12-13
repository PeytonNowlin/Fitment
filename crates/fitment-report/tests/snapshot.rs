use fitment_core::finding::{Finding, Location};
use fitment_core::rule::RuleId;
use fitment_core::severity::Severity;
use fitment_report::{format_validation, OutputFormat, ValidationReport};

fn sample_report() -> ValidationReport {
    ValidationReport {
        coverage: fitment_core::Coverage::new(fitment_core::Mode::Basic, Some("4.2".into()), false),
        tool: "Fitment".into(),
        version: "0.1.0".into(),
        aces_version: "4.2".into(),
        file: "catalog.xml".into(),
        app_count: 1,
        finding_count: 1,
        summary: None,
        findings: vec![Finding::new(
            RuleId::xsd_structure(),
            Severity::Error,
            "App requires BaseVehicle",
            Location {
                file: "catalog.xml".into(),
                line: Some(10),
                column: Some(4),
                app_id: Some("42".into()),
                byte_offset: Some(512),
            },
        )],
    }
}

#[test]
fn human_snapshot() {
    let report = sample_report();
    insta::assert_snapshot!(format_validation(OutputFormat::Human, &report).unwrap());
}

#[test]
fn json_snapshot() {
    let report = sample_report();
    insta::assert_snapshot!(format_validation(OutputFormat::Json, &report).unwrap());
}

#[test]
fn sarif_snapshot() {
    let report = sample_report();
    insta::assert_snapshot!(format_validation(OutputFormat::Sarif, &report).unwrap());
}
