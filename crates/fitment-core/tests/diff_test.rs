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

#[test]
fn formatting_and_record_order_do_not_edit_fitment() {
    let old = parser::parse_file(fixture("invalid/duplicate_apps.xml")).unwrap();
    let mut new = old.apps.clone();
    new.reverse();
    for app in &mut new {
        app.location.line += 10;
        app.location.byte_offset += 128;
    }
    let diff = diff_apps(&old.apps, &new);
    assert!(diff.modified.is_empty() && diff.added.is_empty() && diff.removed.is_empty());
}

#[test]
fn preserve_variants_with_the_same_part_vehicle_and_position() {
    let mut old = parser::parse_file(fixture("invalid/duplicate_apps.xml"))
        .unwrap()
        .apps;
    old[0].engine_base_id = Some(301);
    old[1].engine_base_id = Some(302);
    let mut new = old.clone();
    new[0].quantity = Some("2".into());
    let diff = diff_apps(&old, &new);
    assert_eq!(diff.modified.len(), 1);
    assert_eq!(diff.modified[0].app_id, "1");
    assert_eq!(diff.modified[0].changed_fields, ["Quantity"]);
    insta::assert_json_snapshot!("quantity_change", diff);
    let diff = diff_apps(&old, &old[1..]);
    assert_eq!(diff.removed.len(), 1);
    assert_eq!(diff.removed[0].app_id, "1");
    let diff = diff_apps(&old[1..], &old);
    assert_eq!(diff.added.len(), 1);
    assert_eq!(diff.added[0].app_id, "1");
}
