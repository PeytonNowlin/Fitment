use std::process::Command;

#[test]
fn info_runs() {
    let bin = env!("CARGO_BIN_EXE_fitment");
    let output = Command::new(bin)
        .arg("info")
        .output()
        .expect("run fitment info");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("fitment"));
    assert!(stdout.contains("4.2"));
}
