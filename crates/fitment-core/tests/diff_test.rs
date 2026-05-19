use fitment_core::diff::diff_apps;
use fitment_core::model::App;
use fitment_core::parser;

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

#[test]
fn diff_detects_added_and_removed() {
    let old = parser::parse_file(fixture("valid/minimal.xml")).unwrap();
    let new_doc = parser::parse_file(fixture("invalid/duplicate_apps.xml")).unwrap();
    let diff = diff_apps(&old.apps, &new_doc.apps);
    assert!(!diff.added.is_empty() || !diff.removed.is_empty() || !diff.modified.is_empty());
}

#[test]
fn identity_key_stable() {
    let app = App {
        app_id: "1".into(),
        part: Some("P".into()),
        base_vehicle_id: Some(1),
        part_type_id: Some(2),
        position_id: Some(3),
        ..Default::default()
    };
    assert_eq!(app.identity_key(), "P|1|2|3");
}
