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

#[test]
fn cancel_and_restart_keep_batch_boundaries_invisible() {
    use fitment_core::pipeline::{run_validation_with_progress, Stage};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("large.xml");
    let mut xml = String::from("<ACES version='4.2'><Header><Company>Example</Company><TransferDate>2026-01-29</TransferDate></Header>\n");
    for i in 0..10000 {
        let part = if i == 9999 { 0 } else { i };
        xml.push_str(&format!("<App action='A' id='{i}'><BaseVehicle id='1001'/><PartType id='500'/><Part>TEST-{part}</Part></App>\n"));
    }
    xml.push_str("<Footer><RecordCount>10000</RecordCount></Footer></ACES>");
    std::fs::write(&file, xml).unwrap();
    let mut events = Vec::new();
    let cancelled = run_validation_with_progress(&file, ValidationOptions::default(), |event| {
        events.push(event);
        if event.applications > 0 {
            anyhow::bail!("cancelled");
        }
        Ok(())
    });
    assert!(cancelled.is_err());
    assert_eq!(events[0].stage, Stage::Preparing);
    assert!(events.last().unwrap().applications < 10000);
    let mut previous = 0;
    let report = run_validation_with_progress(&file, ValidationOptions::default(), |event| {
        assert!(event.applications >= previous);
        previous = event.applications;
        Ok(())
    })
    .unwrap();
    assert_eq!(previous, 10000);
    assert_eq!(report.app_count, 10000);
    assert_eq!(report.findings.len(), 1);
    let last = &report.findings[0];
    assert_eq!(last.related_app(), Some("0"));
    assert_eq!(last.location.line, Some(10001));
    assert_eq!(last.part(), Some("TEST-0"));
}

#[test]
fn release_dates_are_separate_from_reference_id_findings() {
    use fitment_refdb::{install_set, RefDb};
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("data.duckdb");
    let vc = dir.path().join("VCdb_20260129");
    let pc = dir.path().join("PCdb_20260228");
    for (path, name) in [(&vc, "vcdb"), (&pc, "pcdb")] {
        std::fs::create_dir(path).unwrap();
        for row in std::fs::read_dir(fixture("refdb-mini").join(name)).unwrap() {
            let item = row.unwrap();
            std::fs::copy(item.path(), path.join(item.file_name())).unwrap();
        }
    }
    install_set(&database, None, &[vc, pc, fixture("refdb-mini/qdb")]).unwrap();
    let report = run_validation(
        fixture("examples/brake-pads-corrected.xml"),
        ValidationOptions {
            refdb: Some(Arc::new(RefDb::open_read_only(database).unwrap())),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(report.coverage.references.len(), 3);
    assert_eq!(report.coverage.references[0].status, "match");
    assert_eq!(report.coverage.references[1].status, "mismatch");
    assert_eq!(report.coverage.references[2].status, "unknown");
    assert!(report
        .findings
        .iter()
        .all(|f| f.severity != fitment_core::Severity::Error));
}

#[test]
fn repeated_single_value_constraints_cannot_silently_replace_existing_values() {
    for invalid in [
        "<EngineBase id='101'/><EngineBase id='102'/>",
        "<Qty>1</Qty><Qty>2</Qty>",
        "<Part/><Part>OTHER</Part>",
    ] {
        let findings = pair(invalid, "<EngineBase id='103'/>");
        assert!(
            findings
                .iter()
                .any(|f| f.severity == fitment_core::Severity::Error
                    && f.location.app_id.as_deref() == Some("9")),
            "{invalid}"
        );
    }
}

#[test]
fn a_catalog_smaller_than_one_batch_still_reports_the_checking_stage() {
    use fitment_core::pipeline::{run_validation_with_progress, Stage};
    let mut seen = Vec::new();
    run_validation_with_progress(
        fixture("examples/brake-pads.xml"),
        ValidationOptions::default(),
        |p| {
            seen.push((p.stage, p.applications));
            Ok(())
        },
    )
    .unwrap();
    assert!(seen.contains(&(Stage::Checking, 2)));
    assert_eq!(seen.last(), Some(&(Stage::Organizing, 2)));
}

#[test]
fn matching_keeps_first_evidence_across_variants_and_batched_exports() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("variants.xml");
    let mut xml = String::from("<ACES version='4.2'><Header><Company>Example</Company><TransferDate>2026-01-29</TransferDate></Header>\n");
    let record = |id: &str, action: &str, brand: &str, engine: u32, part: &str| {
        format!(
        "<App action='{action}' id='{id}'><BaseVehicle id='1001'/><EngineBase id='{engine}'/><PartType id='500'/><Part BrandAAIAID='{brand}'>{part}</Part></App>\n"
    )
    };
    xml.push_str(&record("0001", "A", "AAAA", 1, "DEMO|X"));
    xml.push_str(&record("0002", "A", "AAAA", 2, "DEMO|X"));
    xml.push_str(&record("0003", "A", "BBBB", 2, "DEMO|X"));
    xml.push_str(&record("0004", "D", "AAAA", 2, "DEMO|X"));
    for i in 5..10_000 {
        xml.push_str(&record(
            &i.to_string(),
            "A",
            "AAAA",
            i,
            &format!("DEMO-{i}"),
        ));
    }
    xml.push_str(&record("10000", "A", "AAAA", 2, "DEMO|X"));
    xml.push_str(&record("10001", "A", "AAAA", 1, "DEMO|X"));
    xml.push_str(&record("10002", "A", "BBBB", 2, "DEMO|X"));
    xml.push_str(&record("10003", "D", "AAAA", 2, "DEMO|X"));
    xml.push_str("<Footer><RecordCount>10003</RecordCount></Footer></ACES>");
    std::fs::write(&file, &xml).unwrap();

    let stream = run_validation(&file, ValidationOptions::default()).unwrap();
    let one_batch = run_validation(
        &file,
        ValidationOptions {
            fail_fast: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&stream.findings).unwrap(),
        serde_json::to_value(&one_batch.findings).unwrap()
    );
    assert_eq!(stream.summary, one_batch.summary);
    assert_eq!(stream.findings.len(), 4);
    for (index, other) in ["0002", "0001", "0003", "0004"].into_iter().enumerate() {
        let finding = &stream.findings[index];
        assert_eq!(finding.rule_id, RuleId::duplicate_app());
        assert_eq!(finding.related_app(), Some(other));
        assert_eq!(finding.location.line.unwrap() as usize, 10_001 + index);
        let start = finding.location.byte_offset.unwrap() as usize;
        assert!(xml[start..].starts_with(&format!(
            "<App action='{}' id='{}'",
            if index == 3 { "D" } else { "A" },
            10_000 + index
        )));
    }
}
