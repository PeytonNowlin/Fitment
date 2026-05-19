use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn mini_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/refdb-mini")
}

fn assert_lookup_matches_query(
    db: &RefDb,
    base_vehicle_id: u32,
    attrs: BTreeMap<&str, Option<u32>>,
) {
    let lookup = db.load_lookup().unwrap();
    let sql_ok = db.valid_vehicle_combo(base_vehicle_id, &attrs).unwrap();
    let lookup_ok = lookup.valid_vehicle_combo(base_vehicle_id, &attrs);
    assert_eq!(
        sql_ok, lookup_ok,
        "lookup/SQL mismatch for bv={base_vehicle_id} attrs={attrs:?}"
    );
}

#[test]
fn lookup_matches_query_on_mini_refdb() {
    let db = RefDb::open_in_memory().unwrap();
    let root = mini_dir();
    import_vcdb(&db, root.join("vcdb")).unwrap();
    import_pcdb(&db, root.join("pcdb")).unwrap();
    import_qdb(&db, root.join("qdb")).unwrap();

    let no_attrs = BTreeMap::new();
    assert_lookup_matches_query(&db, 1001, no_attrs.clone());

    let mut submodel_only = BTreeMap::new();
    submodel_only.insert("sub_model_id", Some(5));
    assert_lookup_matches_query(&db, 1001, submodel_only);

    let mut region_only = BTreeMap::new();
    region_only.insert("region_id", Some(1));
    assert_lookup_matches_query(&db, 1001, region_only);

    let mut both = BTreeMap::new();
    both.insert("sub_model_id", Some(5));
    both.insert("region_id", Some(1));
    assert_lookup_matches_query(&db, 1001, both);

    let mut bad_submodel = BTreeMap::new();
    bad_submodel.insert("sub_model_id", Some(999));
    assert_lookup_matches_query(&db, 1001, bad_submodel);
}

#[test]
fn lookup_matches_query_engine_without_submodel() {
    let db = RefDb::open_in_memory().unwrap();
    db.with_conn(|conn| {
        conn.execute_batch(
            r#"
            INSERT INTO base_vehicle (base_vehicle_id) VALUES (2000);
            INSERT INTO vehicle (vehicle_id, base_vehicle_id, sub_model_id, region_id)
                VALUES (1, 2000, 10, 20);
            INSERT INTO engine_config (engine_config_id, engine_base_id)
                VALUES (1, 100);
            INSERT INTO vehicle_to_engine_config (vehicle_id, engine_config_id)
                VALUES (1, 1);
            "#,
        )?;
        Ok(())
    })
    .unwrap();

    let lookup = db.load_lookup().unwrap();
    let mut attrs = BTreeMap::new();
    attrs.insert("engine_base_id", Some(100));

    assert!(db.valid_vehicle_combo(2000, &attrs).unwrap());
    assert!(lookup.valid_vehicle_combo(2000, &attrs));

    attrs.insert("sub_model_id", Some(10));
    assert!(lookup.valid_vehicle_combo(2000, &attrs));
    assert!(db.valid_vehicle_combo(2000, &attrs).unwrap());

    attrs.insert("sub_model_id", Some(99));
    assert!(!lookup.valid_vehicle_combo(2000, &attrs));
    assert!(!db.valid_vehicle_combo(2000, &attrs).unwrap());
}
