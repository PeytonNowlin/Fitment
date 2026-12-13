//! Synthetic rows deliberately offer incompatible choices within the same base vehicle.
use fitment_core::{run_validation, RuleId, ValidationOptions};
use fitment_refdb::{inspect_source, install_set, RefDb};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn mini(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/refdb-mini")
        .join(kind)
}

fn vehicle_source(root: &Path) -> PathBuf {
    let vc = root.join("vehicles");
    fs::create_dir(&vc).unwrap();
    for item in fs::read_dir(mini("vcdb")).unwrap() {
        let item = item.unwrap();
        fs::copy(item.path(), vc.join(item.file_name())).unwrap();
    }
    let tables = [
        ("Vehicle", "VehicleID|BaseVehicleID|SubmodelID|RegionID\n1|1001|5|1\n2|1001|6|1"),
        ("VehicleToBodyStyleConfig", "VehicleID|BodyStyleConfigID\n1|90\n1|91\n2|92"),
        ("BodyStyleConfig", "BodyStyleConfigID|BodyTypeID|BodyNumDoorsID\n90|1|4\n91|2|2\n92|1|2"),
        ("VehicleToDriveType", "VehicleID|DriveTypeID\n1|20\n2|21"),
        ("VehicleToWheelBase", "VehicleID|WheelBaseID\n1|30\n2|31"),
        ("VehicleToMfrBodyCode", "VehicleID|MfrBodyCodeID\n1|40\n2|41"),
        ("VehicleToBedConfig", "VehicleID|BedConfigID\n1|9\n2|10"),
        ("BedConfig", "BedConfigID|BedLengthID|BedTypeID\n9|50|51\n10|52|53"),
        ("VehicleToBrakeConfig", "VehicleID|BrakeConfigID\n1|6\n2|7"),
        ("BrakeConfig", "BrakeConfigID|FrontBrakeTypeID|RearBrakeTypeID|BrakeSystemID\n6|60|61|62\n7|63|64|65"),
        ("VehicleToSteeringConfig", "VehicleID|SteeringConfigID\n1|7\n2|8"),
        ("SteeringConfig", "SteeringConfigID|SteeringSystemID|SteeringTypeID\n7|70|71\n8|72|73"),
        ("VehicleToTransmission", "VehicleID|TransmissionID\n1|300\n1|301\n2|302"),
        ("Transmission", "TransmissionID|TransmissionBaseID\n300|1\n301|2\n302|3"),
        ("TransmissionBase", "TransmissionBaseID|TransmissionNumSpeedsID|TransmissionControlTypeID\n1|80|81\n2|82|83\n3|84|85"),
    ];
    for (name, rows) in tables {
        fs::write(vc.join(format!("{name}.txt")), format!("{rows}\n")).unwrap();
    }
    vc
}

fn validate(
    dir: &Path,
    db: Arc<RefDb>,
    options: &str,
) -> anyhow::Result<fitment_core::ValidationResult> {
    let xml = format!(
        r#"<ACES version="4.2"><Header><Company>Example</Company><TransferDate>2026-01-29</TransferDate></Header>
    <App action="A" id="17"><BaseVehicle id="1001"/>{options}<Qty>1</Qty><PartType id="500"/><Part>TEST-17</Part></App>
    <Footer><RecordCount>1</RecordCount></Footer></ACES>"#
    );
    let file = dir.join("option.xml");
    fs::write(&file, xml)?;
    run_validation(
        file,
        ValidationOptions {
            refdb: Some(db),
            ..Default::default()
        },
    )
}

#[test]
fn validate_configuration_pairs_on_one_vehicle_without_crossing_submodels() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.duckdb");
    install_set(
        &path,
        None,
        &[vehicle_source(dir.path()), mini("pcdb"), mini("qdb")],
    )
    .unwrap();
    let db = Arc::new(RefDb::open_read_only(&path).unwrap());
    let valid = r#"<EngineBase id="200"/><BodyType id="1"/><BodyNumDoors id="4"/><DriveType id="20"/>
        <WheelBase id="30"/><MfrBodyCode id="40"/><BedLength id="50"/><BedType id="51"/>
        <FrontBrakeType id="60"/><RearBrakeType id="61"/><BrakeSystem id="62"/>
        <SteeringSystem id="70"/><SteeringType id="71"/>
        <Transmission id="300"/><TransmissionNumSpeeds id="80"/><TransmissionControlType id="81"/>"#;
    assert!(validate(dir.path(), db.clone(), valid)
        .unwrap()
        .findings
        .is_empty());
    for (from, to) in [
        (4, 2),
        (20, 21),
        (30, 31),
        (40, 41),
        (50, 52),
        (51, 53),
        (60, 63),
        (61, 64),
        (62, 65),
        (70, 72),
        (71, 73),
        (80, 82),
        (81, 83),
        (300, 301),
    ] {
        let invalid = valid.replace(&format!("id=\"{from}\""), &format!("id=\"{to}\""));
        let result = validate(dir.path(), db.clone(), &invalid).unwrap();
        assert_eq!(result.findings.len(), 1, "{from} changed to {to}");
        let finding = &result.findings[0];
        assert_eq!(finding.rule_id, RuleId::vcdb_attributes());
        assert_eq!(finding.part(), Some("TEST-17"));
        assert!(
            finding.message.contains(&to.to_string()),
            "A supplier should know which values to check"
        );
    }
    let second =
        r#"<SubModel id="6"/><BodyType id="1"/><BodyNumDoors id="2"/><DriveType id="21"/>"#;
    assert!(validate(dir.path(), db.clone(), second)
        .unwrap()
        .findings
        .is_empty());
    let lookup = db.load_lookup().unwrap();
    for id in [20, 21] {
        let attrs = BTreeMap::from([("sub_model_id", Some(5)), ("drive_type_id", Some(id))]);
        assert_eq!(db.valid_vehicle_combo(1001, &attrs).unwrap(), id == 20);
        assert_eq!(lookup.valid_vehicle_combo(1001, &attrs), id == 20);
    }
}

#[test]
fn missing_option_tables_are_a_setup_gap_not_a_pass_or_an_invalid_id() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.duckdb");
    install_set(&path, None, &[mini("vcdb"), mini("pcdb"), mini("qdb")]).unwrap();
    let db = Arc::new(RefDb::open_read_only(&path).unwrap());
    let result = validate(dir.path(), db.clone(), "<BodyType id='2'/>");
    let err = result.err().expect("Enhanced needs body style mappings");
    assert!(err.to_string().contains("BodyStyleConfig"));
    assert!(validate(dir.path(), db, "<EngineBase id='200'/>")
        .unwrap()
        .findings
        .is_empty());
}

#[test]
fn reject_a_partial_option_pair_and_keep_the_previous_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.duckdb");
    let vc = vehicle_source(dir.path());
    install_set(&path, None, &[vc.clone(), mini("pcdb"), mini("qdb")]).unwrap();
    fs::remove_file(vc.join("SteeringConfig.txt")).unwrap();
    assert!(inspect_source(&vc).is_err());
    assert!(install_set(&path, Some(&path), &[vc]).is_err());
    let db = Arc::new(RefDb::open_read_only(&path).unwrap());
    assert!(validate(dir.path(), db, "<SteeringSystem id='70'/>")
        .unwrap()
        .findings
        .is_empty());
}

#[test]
fn an_empty_column_does_not_discredit_independent_fields_in_the_same_table() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.duckdb");
    let vc = vehicle_source(dir.path());
    fs::write(
        vc.join("BodyStyleConfig.txt"),
        "BodyStyleConfigID|BodyTypeID|BodyNumDoorsID\n90|1|\n91|2|\n92|1|\n",
    )
    .unwrap();
    install_set(&path, None, &[vc, mini("pcdb"), mini("qdb")]).unwrap();
    let db = Arc::new(RefDb::open_read_only(&path).unwrap());
    assert!(validate(dir.path(), db.clone(), "<BodyType id='1'/>")
        .unwrap()
        .findings
        .is_empty());
    let result = validate(dir.path(), db, "<BodyNumDoors id='4'/>");
    let err = result
        .err()
        .expect("All door counts are missing in this release");
    assert!(err.to_string().contains("BodyNumDoorsID"));
}

#[test]
fn an_unpopulated_engine_attribute_is_a_setup_gap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.duckdb");
    let vc = vehicle_source(dir.path());
    let cfg = vc.join("EngineConfig.txt");
    let table = fs::read_to_string(&cfg).unwrap();
    fs::write(
        cfg,
        format!("{}\n1|1|1|1|200||1|1|1\n", table.lines().next().unwrap()),
    )
    .unwrap();
    install_set(&path, None, &[vc, mini("pcdb"), mini("qdb")]).unwrap();
    let db = Arc::new(RefDb::open_read_only(&path).unwrap());
    assert!(validate(dir.path(), db.clone(), "<EngineBase id='200'/>")
        .unwrap()
        .findings
        .is_empty());
    let result = validate(dir.path(), db, "<FuelType id='1'/>");
    assert!(result
        .err()
        .expect("No fuel data")
        .to_string()
        .contains("EngineConfig.txt"));
}
