use fitment_refdb::{import_pcdb, import_qdb, import_vcdb, RefDb};
use std::path::PathBuf;

fn mini_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/refdb-mini")
}

#[test]
fn imports_mini_refdb() {
    let db = RefDb::open_in_memory().unwrap();
    let root = mini_dir();
    import_vcdb(&db, root.join("vcdb")).unwrap();
    import_pcdb(&db, root.join("pcdb")).unwrap();
    import_qdb(&db, root.join("qdb")).unwrap();

    assert!(db.basevehicle_exists(1001).unwrap());
    assert!(!db.basevehicle_exists(8888).unwrap());
    assert!(db.part_type_exists(500).unwrap());
    assert!(db.position_valid_for_part_type(500, 1).unwrap());
    assert!(!db.position_valid_for_part_type(500, 99).unwrap());
    assert!(db.qualifier_exists(10).unwrap());
}
