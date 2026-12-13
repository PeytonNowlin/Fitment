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

#[test]
fn writing_a_report_propagates_io_errors_and_preserves_machine_output() {
    use fitment_report::write_validation;
    let mut report = sample_report();
    report.findings.push(report.findings[0].clone());
    report.finding_count = 2;
    for format in [
        OutputFormat::Json,
        OutputFormat::Ndjson,
        OutputFormat::Csv,
        OutputFormat::Human,
        OutputFormat::Sarif,
    ] {
        let mut buffer = Vec::new();
        write_validation(format, &report, &mut buffer).unwrap();
        if format != OutputFormat::Human {
            assert_eq!(
                buffer,
                format_validation(format, &report).unwrap().as_bytes()
            );
        } else {
            assert!(!buffer.contains(&0x1b));
        }
        let mut bytes = [0u8; 10];
        assert!(write_validation(format, &report, &mut bytes[..]).is_err());
    }
    let rows = format_validation(OutputFormat::Ndjson, &report).unwrap();
    assert_eq!(rows.lines().count(), report.finding_count);
    for row in rows.lines() {
        let value: serde_json::Value = serde_json::from_str(row).unwrap();
        assert_eq!(value["coverage"]["mode"], "basic");
        assert_eq!(value["location"]["line"], 10);
        assert_eq!(value["location"]["byte_offset"], 512);
    }
}
