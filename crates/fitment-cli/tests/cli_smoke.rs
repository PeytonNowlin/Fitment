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
