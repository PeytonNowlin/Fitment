//! CLI smoke tests: exit codes and output formats against fixtures.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_fitment")
}

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn fixture(rel: &str) -> PathBuf {
    fixtures_root().join(rel)
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("failed to run fitment {:?}: {e}", args))
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn exit_code(out: &Output) -> i32 {
    out.status.code().expect("process terminated by signal")
}

#[test]
fn info_runs() {
    let out = run(&["info"]);
    assert_eq!(
        exit_code(&out),
        0,
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = stdout_str(&out);
    assert!(stdout.contains("fitment"), "stdout={stdout}");
    assert!(stdout.contains("4.2"), "stdout={stdout}");
}

#[test]
fn validate_minimal_exits_zero() {
    let path = fixture("valid/minimal.xml");
    let out = run(&["validate", path.to_str().unwrap()]);
    assert_eq!(
        exit_code(&out),
        0,
        "stderr={} stdout={}",
        String::from_utf8_lossy(&out.stderr),
        stdout_str(&out)
    );
}

#[test]
fn validate_wrong_version_exits_one() {
    let path = fixture("invalid/wrong_aces_version.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(
        exit_code(&out),
        1,
        "expected error exit; stdout={}",
        stdout_str(&out)
    );
    let v: Value = serde_json::from_str(&stdout_str(&out)).expect("json output");
    assert_eq!(v["tool"], "Fitment");
    assert!(
        v["finding_count"].as_u64().unwrap_or(0) >= 1,
        "expected findings: {v}"
    );
    let findings = v["findings"].as_array().expect("findings array");
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "FIT001" && f["severity"] == "error"),
        "expected FIT001 error: {findings:?}"
    );
}

#[test]
fn validate_warnings_only_exits_zero() {
    // Duplicates are FIT002 warning; exit code is 1 only for remaining error-severity findings.
    let path = fixture("invalid/duplicate_apps.xml");
    let out = run(&[
        "validate",
        path.to_str().unwrap(),
        "--format",
        "json",
        "--severity",
        "warning",
    ]);
    assert_eq!(
        exit_code(&out),
        0,
        "warnings must not fail the process; stdout={}",
        stdout_str(&out)
    );
    let v: Value = serde_json::from_str(&stdout_str(&out)).expect("json");
    assert!(v["finding_count"].as_u64().unwrap_or(0) >= 1);
    let findings = v["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "FIT002"),
        "expected FIT002: {findings:?}"
    );
}

#[test]
fn validate_json_format_shape() {
    let path = fixture("valid/minimal.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(exit_code(&out), 0);
    let v: Value = serde_json::from_str(&stdout_str(&out)).expect("json");
    assert_eq!(v["tool"], "Fitment");
    assert_eq!(v["aces_version"], "4.2");
    assert!(v["version"].is_string());
    assert!(v["file"].as_str().unwrap().contains("minimal.xml"));
    assert_eq!(v["app_count"], 1);
    assert_eq!(v["finding_count"], 0);
    assert!(v["findings"].as_array().unwrap().is_empty());
}

#[test]
fn validate_json_summary_flag() {
    let path = fixture("invalid/duplicate_apps.xml");
    let out = run(&[
        "validate",
        path.to_str().unwrap(),
        "--format",
        "json",
        "--summary",
    ]);
    assert_eq!(exit_code(&out), 0);
    let v: Value = serde_json::from_str(&stdout_str(&out)).expect("json");
    assert!(
        v.get("summary").is_some(),
        "expected summary object with --summary: {v}"
    );
}

#[test]
fn validate_sarif_format_shape() {
    let path = fixture("invalid/wrong_aces_version.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "sarif"]);
    assert_eq!(exit_code(&out), 1);
    let v: Value = serde_json::from_str(&stdout_str(&out)).expect("sarif json");
    assert_eq!(v["version"], "2.1.0");
    assert!(
        v["$schema"].as_str().unwrap_or("").contains("sarif"),
        "schema: {}",
        v["$schema"]
    );
    let runs = v["runs"].as_array().expect("runs");
    assert!(!runs.is_empty());
    assert_eq!(runs[0]["tool"]["driver"]["name"], "Fitment");
    let results = runs[0]["results"].as_array().expect("results");
    assert!(
        !results.is_empty(),
        "expected SARIF results for error fixture"
    );
    // Fitment serializes SARIF result rule ids as snake_case `rule_id`.
    assert!(
        results.iter().any(|r| r["rule_id"] == "FIT001"),
        "expected FIT001 in SARIF results: {results:?}"
    );
}

#[test]
fn validate_ndjson_one_finding_per_line() {
    let path = fixture("invalid/duplicate_apps.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "ndjson"]);
    assert_eq!(exit_code(&out), 0);
    let stdout = stdout_str(&out);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.is_empty()).collect();
    assert!(!lines.is_empty(), "expected NDJSON findings");
    for line in &lines {
        let v: Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("each NDJSON line must be an object: {e}; line={line}"));
        assert!(v.get("rule_id").is_some(), "line missing rule_id: {line}");
        assert!(v.get("severity").is_some(), "line missing severity: {line}");
        assert!(v.get("message").is_some(), "line missing message: {line}");
    }
}

#[test]
fn validate_unknown_format_fails() {
    let path = fixture("valid/minimal.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "xml"]);
    assert_ne!(exit_code(&out), 0);
}

#[test]
fn validate_human_format_runs() {
    let path = fixture("valid/minimal.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--format", "human"]);
    assert_eq!(exit_code(&out), 0);
}

/// Ensure fixture paths resolve (catches wrong CARGO_MANIFEST layout in CI-like envs).
#[test]
fn fixtures_exist() {
    assert!(Path::new(&fixture("valid/minimal.xml")).is_file());
    assert!(Path::new(&fixture("invalid/wrong_aces_version.xml")).is_file());
    assert!(Path::new(&fixture("invalid/duplicate_apps.xml")).is_file());
}

#[test]
fn basic_never_opens_a_configured_reference_path() {
    let sample = fixture("valid/minimal.xml");
    let path = sample.to_str().unwrap();
    let normal = run(&["validate", path, "--format", "json"]);
    let explicit = run(&[
        "validate", path, "--mode", "basic", "--refdb", path, "--format", "json",
    ]);
    assert_eq!(
        exit_code(&explicit),
        0,
        "{}",
        String::from_utf8_lossy(&explicit.stderr)
    );
    assert_eq!(normal.stdout, explicit.stdout);
    let v: Value = serde_json::from_slice(&explicit.stdout).unwrap();
    assert_eq!(v["coverage"]["mode"], "basic");
    assert_eq!(
        v["coverage"]["checked"],
        serde_json::json!(["FIT001", "FIT002", "FIT003", "FIT004"])
    );
    assert_eq!(
        v["coverage"]["skipped"],
        serde_json::json!(["FIT005", "FIT006", "FIT007", "FIT008"])
    );
    assert_eq!(v["coverage"]["input_version"], "4.2");
}

#[test]
fn missing_reference_set_does_not_create_a_database_or_report_invalid_ids() {
    let path = std::env::temp_dir().join(format!("fitment-missing-{}.duckdb", std::process::id()));
    assert!(!path.exists());
    let out = run(&[
        "validate",
        fixture("valid/minimal.xml").to_str().unwrap(),
        "--refdb",
        path.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_ne!(exit_code(&out), 0);
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Basic"));
    assert!(!path.exists());
}

#[test]
fn coverage_survives_export_and_fail_fast_never_claims_catalog_checks() {
    let f = fixture("examples/brake-pads.xml");
    let file = f.to_str().unwrap();
    let out = run(&["validate", file, "--format", "sarif", "--fail-fast"]);
    let sarif: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        sarif["runs"][0]["properties"]["coverage"]["checked"],
        serde_json::json!(["FIT001"])
    );
    assert_eq!(
        sarif["runs"][0]["properties"]["coverage"]["stopped_early"],
        true
    );
    let out = run(&["validate", file, "--format", "ndjson"]);
    let line: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(line["coverage"]["mode"], "basic");
    assert_eq!(line["details"]["part"], "BP-205");
    let out = run(&["validate", file]);
    assert!(stdout_str(&out).contains("IDs were not checked"));
}

#[test]
fn explicit_basic_ignores_a_complete_set_while_refdb_alone_runs_enhanced() {
    let dir = std::env::temp_dir().join(format!("fitment-complete-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("test.duckdb");
    let db = path.to_str().unwrap();
    for kind in ["vcdb", "pcdb", "qdb"] {
        let drop = fixture("refdb-mini").join(kind);
        let out = run(&[
            &format!("import-{kind}"),
            drop.to_str().unwrap(),
            "--to",
            db,
        ]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let input = fixture("invalid/bad_vcdb.xml");
    let file = input.to_str().unwrap();
    let basic = run(&["validate", file, "--format", "json"]);
    let configured = run(&[
        "validate", file, "--mode", "basic", "--refdb", db, "--format", "json",
    ]);
    assert_eq!(basic.stdout, configured.stdout);
    let full = run(&["validate", file, "--refdb", db, "--format", "json"]);
    let v: Value = serde_json::from_slice(&full.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&full.stderr)));
    assert_eq!(v["coverage"]["mode"], "enhanced");
    assert_eq!(exit_code(&full), 1);
    assert!(v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "FIT005"));
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn supplier_csv_gives_a_fix_and_coverage_without_local_paths_or_xml() {
    let file = fixture("examples/brake-pads.xml");
    let out = run(&["validate", file.to_str().unwrap(), "--format", "csv"]);
    let csv = stdout_str(&out);
    assert!(csv.contains("Missing vehicle"), "{csv}");
    assert!(csv.contains("BP-205") && csv.contains("\"17\""));
    assert!(csv.contains("Select the intended vehicle"));
    assert!(csv.contains("Basic") && csv.contains("FIT005"));
    assert!(!csv.contains("fixtures/") && !csv.contains("<App"));
    assert_eq!(csv.lines().count(), 2);
    assert_eq!(exit_code(&out), 1);
}

#[test]
fn csv_treats_untrusted_part_numbers_as_text() {
    let file = std::env::temp_dir().join(format!("formula-{}.xml", std::process::id()));
    let xml = std::fs::read_to_string(fixture("examples/brake-pads.xml")).unwrap();
    std::fs::write(&file, xml.replace("BP-205", "=1+1,&quot;test&quot;")).unwrap();
    let out = run(&["validate", file.to_str().unwrap(), "--format", "csv"]);
    std::fs::remove_file(file).unwrap();
    assert!(stdout_str(&out).contains("\"'=1+1,\"\"test\"\"\""));
}

#[test]
fn an_invalid_exclusion_cannot_hide_a_whole_rule() {
    let path = std::env::temp_dir().join(format!("exclusions-{}.txt", std::process::id()));
    let source = fixture("examples/brake-pads.xml");
    for line in ["FIT001:app=23", "FIT001:app_id=", "FIT001:", "FIT999"] {
        std::fs::write(&path, format!("# comment\n{line}\n")).unwrap();
        let out = run(&[
            "validate",
            source.to_str().unwrap(),
            "--suppress",
            path.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert_ne!(exit_code(&out), 0, "{line} hid a finding");
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("line 2"));
    }
    std::fs::write(&path, "FIT001:app_id=17").unwrap();
    let out = run(&[
        "validate",
        source.to_str().unwrap(),
        "--suppress",
        path.to_str().unwrap(),
        "--format",
        "json",
    ]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(exit_code(&out), 0);
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["coverage"]["suppressed"], 1);
}

#[test]
fn progress_is_opt_in_and_never_pollutes_the_report() {
    let path = fixture("examples/brake-pads.xml");
    let args = ["validate", path.to_str().unwrap(), "--format", "ndjson"];
    let quiet = run(&args);
    assert!(quiet.stderr.is_empty());
    let progress = run(&[&args[..], &["--progress"]].concat());
    assert_eq!(exit_code(&progress), 1);
    assert_eq!(progress.stdout, quiet.stdout);
    let lines = String::from_utf8(progress.stderr).unwrap();
    assert!(lines.starts_with("Preparing"), "{lines}");
    assert!(lines.contains("Checking 2 applications"), "{lines}");
    assert!(lines.contains("Organizing"), "{lines}");
    let row: Value = serde_json::from_slice(&progress.stdout).unwrap();
    assert_eq!(row["rule_id"], "FIT001");
    assert_eq!(row["location"]["app_id"], "17");
    assert_eq!(row["coverage"]["mode"], "basic");
}

#[test]
fn redirected_human_reports_are_plain_text() {
    let path = fixture("examples/brake-pads.xml");
    let out = run(&["validate", path.to_str().unwrap(), "--summary"]);
    assert_eq!(exit_code(&out), 1);
    assert!(!out.stdout.contains(&0x1b));
    assert!(stdout_str(&out).contains("FIT001"));
}
