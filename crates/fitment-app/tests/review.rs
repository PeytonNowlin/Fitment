use fitment_app::{
    build_report,
    review::{Query, Review},
    validate, ValidateParams,
};
use fitment_core::Mode;
use std::path::PathBuf;
use std::sync::Arc;

fn review(file: &str, prior: Option<&Review>) -> Review {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(file);
    let result = validate(ValidateParams {
        file: file.clone(),
        mode: Mode::Basic,
        refdb: None,
        severity: "all".into(),
        suppress: None,
        threads: None,
        fail_fast: false,
    })
    .unwrap();
    Review::new(
        Arc::new(build_report(&file, result, true)),
        prior.map(|p| p.report.clone()),
    )
}

#[test]
fn explain_share_and_confirm_a_correction_without_disclosing_private_data() {
    let original = review("examples/brake-pads.xml", None);
    let page = original.page(&Query::default());
    assert_eq!(page.groups[0].title, "Missing vehicle");
    assert_eq!(page.groups[0].count, 1);
    let issue = &page.items[0];
    assert_eq!(issue.part.as_deref(), Some("BP-205"));
    assert!(issue.share.contains("Application 17"));
    assert!(issue.share.contains("Select the intended vehicle"));
    assert!(issue.share.contains("IDs were not checked"));
    assert!(!issue.share.contains("fixtures") && !issue.share.contains('<'));
    let repeated = review("examples/brake-pads.xml", Some(&original));
    assert_eq!(repeated.summary().comparison.unwrap().remaining, 1);
    let fixed = review("examples/brake-pads-corrected.xml", Some(&repeated));
    let changes = fixed.summary().comparison.unwrap();
    assert_eq!(
        (changes.resolved, changes.remaining, changes.new),
        (1, 0, 0)
    );
    assert!(changes.reliable);
    assert!(fixed.page(&Query::default()).items.is_empty());
    let resolved = fixed.page(&Query {
        view: "resolved".into(),
        ..Default::default()
    });
    assert_eq!(resolved.items[0].app_id.as_deref(), Some("17"));
    let returned = review("examples/brake-pads.xml", Some(&fixed));
    assert_eq!(returned.summary().comparison.unwrap().new, 1);
}

#[test]
fn grouped_issues_stay_searchable_and_warnings_stay_counted() {
    let original = review("invalid/duplicate_apps.xml", None);
    let summary = original.summary();
    assert!(summary.warnings > 0);
    let page = original.page(&Query {
        search: "dup-1".into(),
        ..Default::default()
    });
    assert_eq!(page.groups.len(), 1);
    assert_eq!(page.items[0].related_app.as_deref(), Some("1"));
    assert!(page.items[0].share.contains("Related application 1"));
    assert_eq!(
        original
            .page(&Query {
                severity: Some("error".into()),
                ..Default::default()
            })
            .matched,
        0
    );
    assert_eq!(original.summary().warnings, summary.warnings);
}

#[test]
fn rechecks_match_repeated_findings_once_each_and_ignore_xml_line_numbers() {
    let issue = review("examples/brake-pads.xml", None);
    let mut old = (*issue.report).clone();
    old.findings = vec![old.findings[0].clone(); 27];
    old.finding_count = 27;
    let mut new = old.clone();
    new.findings.pop();
    new.finding_count = 26;
    new.findings[0].location.line = Some(89);
    let repeated = Review::new(Arc::new(new), Some(Arc::new(old)));
    let changes = repeated.summary().comparison.unwrap();
    assert_eq!(
        (changes.resolved, changes.remaining, changes.new),
        (1, 26, 0)
    );
    let page = repeated.page(&Query::default());
    assert_eq!((page.items.len(), page.total), (25, 26));
    let page = repeated.page(&Query {
        offset: 25,
        ..Default::default()
    });
    assert_eq!((page.items.len(), page.items[0].index), (1, 25));
}

#[test]
fn coverage_changes_always_qualify_recheck_results() {
    let original = review("examples/brake-pads.xml", None);
    let mut changed = (*original.report).clone();
    changed.coverage.mode = Mode::Enhanced;
    let different = Review::new(Arc::new(changed), Some(original.report.clone()));
    let comparison = different.summary().comparison.unwrap();
    assert!(!comparison.reliable);
    assert!(comparison.caution.unwrap().contains("coverage"));
    let mut hidden = (*original.report).clone();
    hidden.coverage.suppressed = 1;
    let suppressed = Review::new(Arc::new(hidden), Some(original.report.clone()));
    assert!(!suppressed.summary().comparison.unwrap().reliable);
    let mut unknown = (*original.report).clone();
    unknown.coverage.mode = Mode::Enhanced;
    let undated = Review::new(Arc::new(unknown.clone()), Some(Arc::new(unknown)));
    assert!(!undated.summary().comparison.unwrap().reliable);
}
