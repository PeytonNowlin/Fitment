use fitment_core::parser;
use fitment_core::pipeline::{run_validation, ValidationOptions};
use fitment_core::rule::RuleId;
use fitment_core::severity::Severity;
use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

#[test]
fn parses_minimal_valid() {
    let doc = parser::parse_file(fixture("valid/minimal.xml")).unwrap();
    assert_eq!(doc.apps.len(), 1);
    assert_eq!(doc.header.aces_version.as_deref(), Some("4.2"));
    assert_eq!(doc.footer.record_count, Some(1));
}

#[test]
fn finds_missing_basevehicle() {
    let result = run_validation(
        fixture("invalid/missing_basevehicle.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::xsd_structure()));
}

#[test]
fn finds_duplicate_apps() {
    let result = run_validation(
        fixture("invalid/duplicate_apps.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::duplicate_app()));
}

#[test]
fn finds_overlap() {
    let result = run_validation(
        fixture("invalid/overlap_apps.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::overlap()));
}

#[test]
fn finds_cnc_overlap() {
    let result = run_validation(
        fixture("invalid/cnc_overlap_apps.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::cnc_overlap()));
}

#[test]
fn finds_wrong_aces_version() {
    let result = run_validation(
        fixture("invalid/wrong_aces_version.xml"),
        ValidationOptions {
            severity_threshold: Severity::Error,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::xsd_structure() && f.severity == Severity::Error));
}

#[test]
fn accepts_aces_4_1_with_warning() {
    let tmp = std::env::temp_dir().join("fitment_aces_4_1.xml");
    std::fs::write(
        &tmp,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.1">
  <Header><Company>Test</Company></Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>X</Part>
  </App>
</ACES>
"#,
    )
    .unwrap();
    let result = run_validation(&tmp, ValidationOptions::default()).unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::xsd_structure()
            && f.severity == Severity::Warning
            && f.message.contains("4.1")));
    assert!(!result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::xsd_structure() && f.severity == Severity::Error));
}

#[test]
fn refdb_basevehicle_check() {
    let db = RefDb::open_in_memory().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/refdb-mini");
    import_vcdb(&db, root.join("vcdb")).unwrap();
    import_pcdb(&db, root.join("pcdb")).unwrap();
    import_qdb(&db, root.join("qdb")).unwrap();
    let result = run_validation(
        fixture("invalid/bad_vcdb.xml"),
        ValidationOptions {
            refdb: Some(Arc::new(db)),
            severity_threshold: Severity::Error,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::vcdb_basevehicle()));
    assert!(
        !result
            .findings
            .iter()
            .any(|f| f.rule_id == RuleId::vcdb_attributes()),
        "FIT006 is redundant when FIT005 fires on the same app"
    );
    assert_eq!(result.summary.suppressed_fit006, 1);
}

#[test]
fn warns_on_record_count_mismatch() {
    let result = run_validation(
        fixture("invalid/bad_record_count.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result.findings.iter().any(|f| {
        f.rule_id == RuleId::xsd_structure()
            && f.severity == Severity::Warning
            && f.message.contains("RecordCount")
    }));
}

#[test]
fn warns_on_unknown_app_element() {
    let result = run_validation(
        fixture("invalid/unknown_app_element.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(result.findings.iter().any(|f| {
        f.rule_id == RuleId::xsd_structure()
            && f.severity == Severity::Warning
            && f.message.contains("NotARealElement")
    }));
}

#[test]
fn fail_fast_skips_duplicate_check() {
    let result = run_validation(
        fixture("invalid/missing_basevehicle.xml"),
        ValidationOptions {
            fail_fast: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::xsd_structure() && f.severity == Severity::Error));
    assert!(!result
        .findings
        .iter()
        .any(|f| f.rule_id == RuleId::duplicate_app()));
}

#[test]
fn broken_xml_never_completes_even_if_an_application_was_already_read() {
    for input in [
        "",
        "<ACES version='4.2'><App id='1'>",
        "<ACES></ACES><ACES/>",
        "<ACES><App id='1'/></ACES>trailing",
        "<ACES><App id='1' id='2'/></ACES>",
        "<ACES><Header>&bad;</Header></ACES>",
        "<data/>",
        "<ACES><App><App/></App></ACES>",
        "<ACES><App><Part>unescaped & company</Part></App></ACES>",
    ] {
        assert!(
            parser::parse_bytes(input.as_bytes()).is_err(),
            "accepted: {input}"
        );
    }
}

#[test]
fn sample_and_its_correction_show_one_actionable_difference_at_the_real_source_location() {
    let path = fixture("examples/brake-pads.xml");
    let result = run_validation(&path, ValidationOptions::default()).unwrap();
    assert_eq!(result.app_count, 2);
    assert_eq!(result.findings.len(), 1, "{:?}", result.findings);
    let issue = &result.findings[0];
    assert_eq!(issue.location.app_id.as_deref(), Some("17"));
    assert_eq!(issue.location.line, Some(23));
    assert_eq!(issue.location.column, Some(3));
    let xml = std::fs::read_to_string(&path).unwrap();
    assert!(xml[issue.location.byte_offset.unwrap() as usize..]
        .starts_with("<App action=\"A\" id=\"17\""));
    assert_eq!(
        issue.details.as_ref().and_then(|d| d["part"].as_str()),
        Some("BP-205")
    );
    let single = xml.replace('\n', "");
    let flat = parser::parse_bytes(single.as_bytes()).unwrap();
    assert_eq!(flat.apps[1].location.line, 1);
    let tag = single.find("<App action=\"A\" id=\"17\"").unwrap();
    assert_eq!(flat.apps[1].location.byte_offset, tag as u64);
    assert_eq!(
        flat.apps[1].location.column,
        single[..tag].chars().count() as u32 + 1
    );
    let fixed = run_validation(
        fixture("examples/brake-pads-corrected.xml"),
        ValidationOptions::default(),
    )
    .unwrap();
    assert!(fixed.findings.is_empty());
}

#[test]
fn empty_catalog_cannot_look_clean_when_the_header_is_valid() {
    let doc = parser::parse_bytes(br#"<ACES version="4.2"><Header><Company>Demo</Company><TransferDate>2026-01-29</TransferDate></Header></ACES>"#).unwrap();
    let findings = fitment_core::schema::validate_document("empty.xml", &doc);
    assert!(findings
        .iter()
        .any(|f| f.severity == Severity::Error && f.message.contains("no applications")));
}

#[test]
fn enhanced_rejects_every_incomplete_combination_before_id_checks() {
    let mini = fixture("refdb-mini");
    for mask in 0..=7 {
        let db = RefDb::open_in_memory().unwrap();
        if mask & 1 != 0 {
            import_vcdb(&db, mini.join("vcdb")).unwrap();
        }
        if mask & 2 != 0 {
            import_pcdb(&db, mini.join("pcdb")).unwrap();
        }
        if mask & 4 != 0 {
            import_qdb(&db, mini.join("qdb")).unwrap();
        }
        let result = run_validation(
            fixture("valid/minimal.xml"),
            ValidationOptions {
                refdb: Some(Arc::new(db)),
                ..Default::default()
            },
        );
        if mask == 7 {
            let report = result.unwrap();
            assert!(report.findings.is_empty());
            assert_eq!(report.coverage.checked.len(), 8);
        } else {
            assert!(result.is_err(), "Enhanced ran with mask {mask}");
        }
    }
}

#[test]
fn source_positions_point_at_the_real_bytes_and_unicode_columns() {
    for prefix in ["", "\u{feff}"] {
        for separator in ["", "\n", "\r", "\r\n"] {
            let before = format!("{prefix}<?xml version='1.0' encoding='UTF-8'?><ACES version='4.2'><Header><Company>Café 🚚</Company></Header>{separator}  <!--é-->");
            let xml = format!(
                "{before}<App action='A' id='17'><Part BrandAAIAID='A&amp;B'>é</Part></App></ACES>"
            );
            let doc = parser::parse_bytes(xml.as_bytes()).unwrap();
            let app = &doc.apps[0];
            assert_eq!(app.brand_aaia_id.as_deref(), Some("A&B"));
            assert_eq!(
                app.location.byte_offset as usize,
                before.len(),
                "{before:?}"
            );
            assert_eq!(app.location.line, if separator.is_empty() { 1 } else { 2 });
            let last_line = before
                .trim_start_matches('\u{feff}')
                .rsplit(['\r', '\n'])
                .next()
                .unwrap();
            assert_eq!(
                app.location.column as usize,
                last_line.chars().count() + 1,
                "{before:?}"
            );
        }
    }
}
