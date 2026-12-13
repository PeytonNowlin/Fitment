//! Build automation for Fitment.

use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

fn main() -> Result<()> {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "generate-fixtures" => generate_fixtures(),
        "check" => check(),
        other => anyhow::bail!("unknown xtask command '{other}', try: generate-fixtures | check"),
    }
}

/// Local quality gate (preferred over GitHub Actions CI).
///
/// Runs:
/// - `cargo fmt --all -- --check`
/// - `cargo clippy --workspace --exclude fitment-desktop --all-targets -- -D warnings`
/// - `cargo test --workspace --exclude fitment-desktop`
fn check() -> Result<()> {
    let root = workspace_root();
    eprintln!("xtask check: workspace {}", root.display());

    run_cargo(
        &root,
        &["fmt", "--all", "--", "--check"],
        "cargo fmt --all -- --check",
    )?;
    run_cargo(
        &root,
        &[
            "clippy",
            "--workspace",
            "--exclude",
            "fitment-desktop",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        "cargo clippy --workspace --exclude fitment-desktop --all-targets -- -D warnings",
    )?;
    run_cargo(
        &root,
        &["test", "--workspace", "--exclude", "fitment-desktop"],
        "cargo test --workspace --exclude fitment-desktop",
    )?;

    eprintln!("xtask check: all green");
    Ok(())
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
}

fn run_cargo(root: &Path, args: &[&str], label: &str) -> Result<()> {
    eprintln!("xtask check: {label}");
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .with_context(|| format!("failed to spawn: cargo {}", args.join(" ")))?;
    ensure_success(status, label)
}

fn ensure_success(status: ExitStatus, label: &str) -> Result<()> {
    if status.success() {
        Ok(())
    } else {
        bail!("{label} failed with {status}");
    }
}

fn generate_fixtures() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let valid = root.join("fixtures/valid/minimal.xml");
    let invalid = root.join("fixtures/invalid");

    if let Some(parent) = valid.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir_all(&invalid)?;

    fs::write(&valid, minimal_valid_aces())?;
    fs::write(
        invalid.join("missing_basevehicle.xml"),
        missing_basevehicle(),
    )?;
    fs::write(invalid.join("duplicate_apps.xml"), duplicate_apps())?;
    fs::write(invalid.join("overlap_apps.xml"), overlap_apps())?;
    fs::write(invalid.join("cnc_overlap_apps.xml"), cnc_overlap_apps())?;
    fs::write(invalid.join("wrong_aces_version.xml"), wrong_aces_version())?;
    fs::write(invalid.join("bad_record_count.xml"), bad_record_count())?;
    fs::write(
        invalid.join("unknown_app_element.xml"),
        unknown_app_element(),
    )?;

    generate_refdb_mini(&root.join("fixtures/refdb-mini"))?;

    eprintln!(
        "fixtures generated under {}",
        root.join("fixtures").display()
    );
    Ok(())
}

fn minimal_valid_aces() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header>
    <Company>Fitment Fixtures</Company>
    <ACESVersion>4.2</ACESVersion>
    <TransferDate>2026-05-18</TransferDate>
  </Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Position id="1"/>
    <Part>ABC-123</Part>
  </App>
  <Footer>
    <RecordCount>1</RecordCount>
  </Footer>
</ACES>
"#
    .to_string()
}

fn missing_basevehicle() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header><ACESVersion>4.2</ACESVersion></Header>
  <App action="A" id="1">
    <PartType id="500"/>
    <Part>NO-BV</Part>
  </App>
</ACES>
"#
    .to_string()
}

fn duplicate_apps() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header><ACESVersion>4.2</ACESVersion></Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>DUP-1</Part>
  </App>
  <App action="A" id="2">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>DUP-1</Part>
  </App>
</ACES>
"#
    .to_string()
}

fn overlap_apps() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header><ACESVersion>4.2</ACESVersion></Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>OVER-1</Part>
    <Qualifier id="10"/>
  </App>
  <App action="A" id="2">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>OVER-1</Part>
    <Qualifier id="20"/>
  </App>
</ACES>
"#
    .to_string()
}

fn cnc_overlap_apps() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header><ACESVersion>4.2</ACESVersion></Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Position id="1"/>
    <Qty>1</Qty>
    <Part>CNC-1</Part>
    <Qualifier id="10"/>
  </App>
  <App action="A" id="2">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Position id="1"/>
    <Qty>2</Qty>
    <Part>CNC-1</Part>
    <Qualifier id="10"/>
  </App>
</ACES>
"#
    .to_string()
}

fn wrong_aces_version() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="5.0">
  <Header><Company>Test</Company></Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Part>X</Part>
  </App>
</ACES>
"#
    .to_string()
}

fn bad_record_count() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header>
    <Company>Fitment Fixtures</Company>
    <ACESVersion>4.2</ACESVersion>
    <TransferDate>2026-05-18</TransferDate>
  </Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Position id="1"/>
    <Part>ABC-123</Part>
  </App>
  <Footer>
    <RecordCount>99</RecordCount>
  </Footer>
</ACES>
"#
    .to_string()
}

fn unknown_app_element() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<ACES version="4.2">
  <Header>
    <Company>Fitment Fixtures</Company>
    <ACESVersion>4.2</ACESVersion>
    <TransferDate>2026-05-18</TransferDate>
  </Header>
  <App action="A" id="1">
    <BaseVehicle id="1001"/>
    <PartType id="500"/>
    <Position id="1"/>
    <Part>ABC-123</Part>
    <NotARealElement id="1"/>
  </App>
</ACES>
"#
    .to_string()
}

fn generate_refdb_mini(dir: &std::path::Path) -> Result<()> {
    fs::create_dir_all(dir.join("vcdb"))?;
    fs::create_dir_all(dir.join("pcdb"))?;
    fs::create_dir_all(dir.join("qdb"))?;

    fs::write(
        dir.join("vcdb/BaseVehicle.txt"),
        "BaseVehicleID|YearID|MakeID|ModelID\n1001|2020|1|1\n",
    )?;
    fs::write(
        dir.join("vcdb/Vehicle.txt"),
        "VehicleID|BaseVehicleID|SubmodelID|RegionID\n1|1001|5|1\n",
    )?;
    fs::write(dir.join("vcdb/EngineConfig.txt"),"EngineConfigID|EngineDesignationID|EngineVINID|ValvesID|EngineBaseID|FuelTypeID|AspirationID|CylinderHeadTypeID|EngineVersionID\n1|1|1|1|200|1|1|1|1\n")?;
    fs::write(
        dir.join("vcdb/VehicleToEngineConfig.txt"),
        "VehicleID|EngineConfigID\n1|1\n",
    )?;
    fs::write(
        dir.join("vcdb/VehicleToTransmission.txt"),
        "VehicleID|TransmissionID\n1|300\n",
    )?;
    fs::write(
        dir.join("pcdb/Parts.txt"),
        "PartTerminologyID|PartTerminologyName|PartsDescriptionID|RevDate\n500|Brake Pad|1|01/01/2020\n",
    )?;
    fs::write(
        dir.join("pcdb/Positions.txt"),
        "PositionID|Position\n1|Front\n",
    )?;
    fs::write(
        dir.join("pcdb/CodeMaster.txt"),
        "CodeMasterID|CategoryID|SubCategoryID|PartTerminologyID|PositionID|RevDate\n1|1|1|500|1|01/01/2020\n",
    )?;
    fs::write(
        dir.join("qdb/Qualifier.txt"),
        "QualifierID|QualifierText|ExampleText|QualifierTypeID|NewQualifierID|WhenModified\n10|With ABS|||6/1/2006\n",
    )?;
    Ok(())
}
