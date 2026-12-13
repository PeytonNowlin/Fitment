//! Paired, synthetic catalogs. Matching is conservative when qualifier semantics are unknown.
use fitment_core::{parser, run_validation, RuleId, ValidationOptions};
use std::path::PathBuf;

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(rel)
}

fn pair(first: &str, second: &str) -> Vec<fitment_core::Finding> {
    let xml = format!(
        r#"<ACES version="4.2">
    <Header><Company>Sample</Company><TransferDate>2026-01-29</TransferDate></Header>
    <App action="A" id="9"><BaseVehicle id="1001"/>{first}<PartType id="500"/><Part>AB-20</Part></App>
    <App action="A" id="10"><BaseVehicle id="1001"/>{second}<PartType id="500"/><Part>AB-20</Part></App>
    <Footer><RecordCount>2</RecordCount></Footer></ACES>"#
    );
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("pair.xml");
    std::fs::write(&path, xml).unwrap();
    run_validation(path, ValidationOptions::default())
        .unwrap()
        .findings
}

#[test]
fn distinguish_duplicates_disjoint_fitments_and_possible_overlaps() {
    let a = "<EngineBase id='101'/>";
    let b = "<EngineBase id='102'/>";
    assert!(pair(a, b).is_empty(), "different engines");
    assert!(pair("<Position id='1'/>", "<Position id='2'/>").is_empty());
    assert!(
        run_validation(
            fixture("valid/distinct_positions.xml"),
            ValidationOptions::default()
        )
        .unwrap()
        .findings
        .is_empty(),
        "two different positions are not a conflict"
    );
    let duplicates = pair(a, a);
    assert_eq!(duplicates.len(), 1);
    assert_eq!(duplicates[0].rule_id, RuleId::duplicate_app());
    assert_eq!(duplicates[0].related_app(), Some("9"));
    assert_eq!(duplicates[0].location.app_id.as_deref(), Some("10"));
    assert_eq!(duplicates[0].details.as_ref().unwrap()["related_line"], 3);
    assert_eq!(pair("", a)[0].rule_id, RuleId::overlap());
    let qualifiers = pair(
        "<Qual id='2'><text>With ABS</text></Qual>",
        "<Qual id='3'><text>Without ABS</text></Qual>",
    );
    assert_eq!(qualifiers.len(), 1);
    assert_eq!(qualifiers[0].rule_id, RuleId::overlap());
    assert!(qualifiers[0].message.contains("Possible"));
    let incompatible = pair("<Qty>1</Qty>", "<Qty>2</Qty>");
    assert_eq!(incompatible[0].rule_id, RuleId::cnc_overlap());
    assert!(incompatible[0].message.contains("quantities"));
    let both = parser::parse_file(fixture("examples/brake-pads.xml")).unwrap();
    assert_eq!(both.apps[0].brand_aaia_id.as_deref(), Some("TEST"));
}

#[test]
fn enhanced_checks_the_vehicle_configuration_part_pair_and_aces_qual_tag() {
    use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
    use std::sync::Arc;
    let db = RefDb::open_in_memory().unwrap();
    let root = fixture("refdb-mini");
    import_vcdb(&db, root.join("vcdb")).unwrap();
    import_pcdb(&db, root.join("pcdb")).unwrap();
    import_qdb(&db, root.join("qdb")).unwrap();
    let db = Arc::new(db);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("catalog.xml");
    let valid = r#"<ACES version="4.2">
    <Header><Company>Example</Company><TransferDate>2026-01-29</TransferDate></Header>
    <App action="A" id="8">
      <BaseVehicle id="1001"/><EngineBase id="200"/><Transmission id="300"/>
      <Qual id="10"><text>With ABS</text></Qual><Qty>1</Qty>
      <PartType id="500"/><Position id="1"/><Part>BP-204</Part>
    </App><Footer><RecordCount>1</RecordCount></Footer></ACES>"#;
    for (from, to, expected) in [
        ("", "", ""),
        ("1001", "1234567", "FIT005"),
        ("200", "400", "FIT006"),
        ("300", "999", "FIT006"),
        ("500", "999", "FIT007"),
        ("500", "121212", "FIT007"),
        ("Qual id=\"10\"", "Qual id=\"501\"", "FIT008"),
    ] {
        std::fs::write(&path, valid.replace(from, to)).unwrap();
        let report = run_validation(
            &path,
            ValidationOptions {
                refdb: Some(db.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let rules: Vec<_> = report
            .findings
            .iter()
            .map(|f| f.rule_id.0.as_str())
            .collect();
        let want = if expected.is_empty() {
            vec![]
        } else {
            vec![expected]
        };
        assert_eq!(rules, want, "{from} -> {to}");
    }
}
