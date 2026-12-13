use crate::state::{AppSettings, Runs};
use crate::validation::{execute, export, ValidateRequest};
use fitment_app::review::Query;
use fitment_core::Mode;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn request(id: &str, sample: Option<&str>, compare: bool) -> ValidateRequest {
    ValidateRequest {
        id: id.into(),
        file: PathBuf::from("unused.xml"),
        mode: Mode::Basic,
        sample: sample.map(str::to_string),
        compare,
        dates: None,
    }
}

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures")
        .join(file)
}

#[test]
fn desktop_samples_use_the_engine_and_confirm_the_fix() {
    let mut runs = Runs::default();
    let mut stages = Vec::new();
    let settings = AppSettings {
        refdb_path: "not-a-database".into(),
        suppress_path: Some("not-a-file".into()),
        ..Default::default()
    };
    let start = runs.start("first", false).unwrap();
    let first = execute(
        request("first", Some("original"), false),
        settings.clone(),
        &start,
        |p| stages.push(p.stage),
    )
    .unwrap();
    runs.finish(&start, Some(Arc::new(first))).unwrap();
    let saved = runs.get("first").unwrap();
    let summary = saved.review.summary();
    assert_eq!((summary.app_count, summary.errors), (2, 1));
    assert_eq!(summary.file, "brake-pads.xml");
    assert!(stages.contains(&fitment_core::pipeline::Stage::Checking));
    let page = saved.review.page(&Query::default());
    assert_eq!(page.items[0].guide.title, "Missing vehicle");
    let snippet = saved.snippet(0, false).unwrap();
    assert!(snippet.contains("BP-205") && !snippet.contains("BP-204"));
    assert!(!saved.review.report.findings[0].location.file.contains('/'));
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("review.csv");
    export(&saved, "csv", &csv).unwrap();
    let body = std::fs::read_to_string(csv).unwrap();
    assert!(body.contains("BP-205") && !body.contains("<App"));
    let correction = runs.start("second", true).unwrap();
    assert!(runs.get("first").is_err());
    let fixed = execute(
        request("second", Some("corrected"), true),
        settings,
        &correction,
        |_| {},
    )
    .unwrap();
    runs.finish(&correction, Some(Arc::new(fixed))).unwrap();
    let result = runs.get("second").unwrap();
    assert_eq!(result.review.summary().comparison.unwrap().resolved, 1);
    assert_eq!(result.review.summary().errors, 0);
}

#[test]
fn cancelled_or_superseded_work_cannot_publish_over_a_new_run() {
    let mut runs = Runs::default();
    let a = runs.start("one", false).unwrap();
    let late = execute(
        request("one", Some("original"), false),
        Default::default(),
        &a,
        |_| {},
    )
    .unwrap();
    runs.cancel("one");
    assert!(execute(
        request("one", Some("original"), false),
        Default::default(),
        &a,
        |_| {}
    )
    .is_err());
    let b = runs.start("two", false).unwrap();
    assert!(runs.finish(&a, Some(Arc::new(late))).is_err());
    let current = execute(
        request("two", Some("corrected"), false),
        Default::default(),
        &b,
        |_| {},
    )
    .unwrap();
    runs.finish(&b, Some(Arc::new(current))).unwrap();
    assert!(runs.get("one").is_err());
    assert_eq!(runs.get("two").unwrap().review.summary().errors, 0);
    runs.forget();
    assert!(runs.get("two").is_err());
}

#[test]
fn failed_corrections_keep_only_the_baseline_for_a_retry() {
    let mut runs = Runs::default();
    let first = runs.start("one", false).unwrap();
    let original = execute(
        request("one", Some("original"), false),
        Default::default(),
        &first,
        |_| {},
    )
    .unwrap();
    runs.finish(&first, Some(Arc::new(original))).unwrap();
    let fail = runs.start("two", true).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let xml = dir.path().join("broken.xml");
    std::fs::write(&xml, "<ACES><App>").unwrap();
    let mut req = request("two", None, true);
    req.file = xml;
    assert!(execute(req, Default::default(), &fail, |_| {}).is_err());
    runs.finish(&fail, None).unwrap();
    assert!(runs.get("one").is_err() && runs.get("two").is_err());
    let retry = runs.start("three", true).unwrap();
    let fixed = execute(
        request("three", Some("corrected"), true),
        Default::default(),
        &retry,
        |_| {},
    )
    .unwrap();
    assert_eq!(fixed.review.summary().comparison.unwrap().resolved, 1);
}

#[test]
fn protect_the_original_and_never_show_xml_from_a_later_export() {
    let dir = tempfile::tempdir().unwrap();
    let xml = dir.path().join("original.xml");
    std::fs::copy(fixture("invalid/duplicate_apps.xml"), &xml).unwrap();
    let mut req = request("id", None, false);
    req.file = xml.clone();
    let run = Runs::default().start("id", false).unwrap();
    let result = execute(req, Default::default(), &run, |_| {}).unwrap();
    let index = result
        .review
        .page(&Query {
            search: "dup-1".into(),
            ..Default::default()
        })
        .items[0]
        .index;
    let first = result.snippet(index, true).unwrap();
    assert!(first.contains("id=\"1\"") && !first.contains("id=\"2\""));
    assert!(result.snippet(index, false).unwrap().contains("id=\"2\""));
    assert!(export(&result, "csv", &xml).is_err());
    assert!(std::fs::read_to_string(&xml).unwrap().starts_with("<?xml"));
    std::fs::write(&xml, "<ACES/>").unwrap();
    assert!(result.snippet(index, false).is_err());
}

#[test]
fn enhanced_cannot_run_when_unconfigured_or_missing_data() {
    for path in ["", "gone.duckdb"] {
        let settings = AppSettings {
            refdb_path: path.into(),
            ..Default::default()
        };
        let mut req = request("broken", None, false);
        req.mode = Mode::Enhanced;
        req.file = fixture("examples/brake-pads.xml");
        let run = Runs::default().start("broken", false).unwrap();
        assert!(execute(req, settings, &run, |_| {}).is_err());
    }
}

// Playwright supplies the IPC bridge, while Rust owns the serialized payloads.
// Regenerate these synthetic fixtures only when the contract changes.
#[test]
fn desktop_review_payload_matches_the_frontend_fixture() {
    let mut runs = Runs::default();
    let mut payload = serde_json::json!({});
    for sample in ["original", "corrected"] {
        let compare = sample == "corrected";
        let run = runs.start(sample, compare).unwrap();
        let stored = execute(
            request(sample, Some(sample), compare),
            Default::default(),
            &run,
            |_| {},
        )
        .unwrap();
        let page = stored.review.page(&Query::default());
        let previous = stored.review.page(&Query {
            view: "resolved".into(),
            ..Default::default()
        });
        payload[sample] = serde_json::json!({
            "summary":stored.review.summary(),
            "page":page,
            "resolved":previous,
            "snippet":stored.snippet(0,false).ok(),
        });
        runs.finish(&run, Some(Arc::new(stored))).unwrap();
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/review.json");
    if std::env::var_os("FITMENT_UPDATE_FIXTURES").is_some() {
        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string_pretty(&payload).unwrap()),
        )
        .unwrap();
    }
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(payload, expected);
}
