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
