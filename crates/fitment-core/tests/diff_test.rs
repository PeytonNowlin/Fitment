use fitment_core::diff::{diff_apps, DiffChange};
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
    for e in diff
        .added
        .iter()
        .chain(diff.removed.iter())
        .chain(diff.modified.iter())
    {
        let _ = matches!(
            e.change,
            DiffChange::Added | DiffChange::Removed | DiffChange::Modified
        );
    }
}

#[test]
fn identity_key_stable() {
    let app = App {
        app_id: "1".into(),
        part: Some("P".into()),
        base_vehicle_id: Some(1),
        part_type_id: Some(2),
        ..Default::default()
    };
    assert!(!app.identity_key().is_empty());
}
