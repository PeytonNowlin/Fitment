//! Import only recognized reference tables. Never unpack arbitrary ZIP paths.
use crate::{import_pcdb, import_qdb, import_vcdb, Dataset, DatasetInfo, RefDb};
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

use crate::equipment::{self, TRANSMISSION_LINK};
use crate::import::ascii::matches_table;
const MAX_ENTRIES: usize = 10_000;
const MAX_TABLE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct SourceInfo {
    pub kind: Dataset,
    pub release: Option<String>,
    pub name: String,
}

pub fn inspect_source(path: &Path) -> Result<SourceInfo> {
    scan(path, None)
}

/// Staging and activation use the same filesystem. A failed load, partial update
/// or interrupted copy leaves the prior database intact. Retention is explicit.
pub fn install_set(
    destination: &Path,
    retain_from: Option<&Path>,
    inputs: &[PathBuf],
) -> Result<Vec<DatasetInfo>> {
    ensure!(
        !inputs.is_empty() && inputs.len() <= 3,
        "Select one download per dataset."
    );
    let parent = destination
        .parent()
        .context("No reference data folder is available.")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".fitment-import-")
        .tempdir_in(parent)?;
    let database = stage.path().join("pending.duckdb");
    let mut selected = BTreeMap::new();
    for (i, path) in inputs.iter().enumerate() {
        ensure!(
            path != destination,
            "Keep the database separate from your downloads."
        );
        let folder = stage.path().join(i.to_string());
        fs::create_dir(&folder)?;
        let source = scan(path, Some(&folder))?;
        ensure!(
            selected
                .insert(source.kind, (folder, source.release))
                .is_none(),
            "Two downloads contain {}. Select just one.",
            source.kind.label()
        );
    }

    if selected.len() < 3 {
        let required = Dataset::ALL
            .iter()
            .filter(|k| !selected.contains_key(k))
            .map(|k| k.label())
            .collect::<Vec<_>>()
            .join(", ");
        let prior = retain_from.with_context(|| format!("Add {required} before importing."))?;
        RefDb::open_read_only(prior)?.require_complete()?;
        fs::copy(prior, &database).context("Cannot stage the existing reference set.")?;
    }

    let info = {
        let db = RefDb::open(&database)?;
        for (kind, (folder, release)) in selected {
            match kind {
                Dataset::Vcdb => import_vcdb(&db, &folder),
                Dataset::Pcdb => import_pcdb(&db, &folder),
                Dataset::Qdb => import_qdb(&db, &folder),
            }
            .with_context(|| {
                format!(
                    "Could not import {}. Check the ASCII download and try again.",
                    kind.label()
                )
            })?;
            db.with_conn(|conn| {
                for (suffix, value) in [
                    ("imported", "local"),
                    ("release", release.as_deref().unwrap_or("")),
                ] {
                    conn.execute(
                        "INSERT OR REPLACE INTO meta (key,value) VALUES (?,?)",
                        [format!("{}_{suffix}", kind.key()), value.to_owned()],
                    )?;
                }
                Ok(())
            })?;
        }
        let info = db.require_complete()?;
        db.with_conn(|conn| {
            conn.execute_batch("CHECKPOINT")?;
            Ok(())
        })?;
        info
    };
    // Reopen the finished file before making it active.
    RefDb::open_read_only(&database)?.require_complete()?;
    fs::rename(&database, destination)
        .context("Could not activate the reference set. Close any open copy and try again.")?;
    Ok(info)
}

fn scan(path: &Path, output: Option<&Path>) -> Result<SourceInfo> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut tables = Tables::default();
    if path.is_dir() {
        let mut paths = Vec::new();
        collect(path, 0, &mut paths, &mut 0)?;
        for path in paths {
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            if let Some((kind, table)) = identify(&filename) {
                tables.add(kind, table, &filename, File::open(&path)?, output)?;
            }
        }
    } else {
        let file = File::open(path).context(
            "Cannot open this download. Choose an accessible ZIP file or extracted folder.",
        )?;
        let mut zip = ZipArchive::new(file)
            .context("Choose an Auto Care ASCII ZIP download or extracted folder.")?;
        ensure!(
            zip.len() <= MAX_ENTRIES,
            "Too many files in this ZIP. Choose one dataset."
        );
        for i in 0..zip.len() {
            let entry = zip
                .by_index(i)
                .context("Unreadable ZIP entry. Try an extracted folder.")?;
            if !entry.is_file() || entry.name().starts_with("__MACOSX/") {
                continue;
            }
            let Some(entry_path) = entry.enclosed_name() else {
                bail!("Unexpected path in ZIP. Choose the original download.")
            };
            let filename = entry_path.file_name().unwrap_or_default().to_string_lossy();
            if let Some((kind, table)) = identify(&filename) {
                ensure!(entry.size() <= MAX_TABLE_BYTES, "{table} exceeds 2 GiB.");
                tables.add(kind, table, &filename, entry, output)?;
            }
        }
    }
    let kind = tables
        .kind
        .context("No supported tables found. Choose a VCdb, PCdb or Qdb ASCII download.")?;
    for required in kind.files() {
        ensure!(
            tables.names.contains(required),
            "{} is missing {required}. Choose a complete download.",
            kind.label()
        );
    }
    ensure!(
        tables.dates.len() <= 1,
        "{} contains tables from different releases.",
        kind.label()
    );
    equipment::verify_pairs(&tables.names)?;
    let release = tables
        .dates
        .into_iter()
        .next()
        .or_else(|| date_in_name(&name));
    Ok(SourceInfo {
        kind,
        release,
        name,
    })
}

fn collect(dir: &Path, depth: usize, paths: &mut Vec<PathBuf>, count: &mut usize) -> Result<()> {
    ensure!(
        depth <= 6,
        "Choose the folder that directly contains the ASCII tables."
    );
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        *count += 1;
        ensure!(
            *count <= MAX_ENTRIES,
            "Too many files. Choose one dataset folder."
        );
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect(&entry.path(), depth + 1, paths, count)?;
        } else if ty.is_file() {
            paths.push(entry.path());
        }
    }
    Ok(())
}

fn identify(name: &str) -> Option<(Dataset, &'static str)> {
    for kind in Dataset::ALL {
        let extra = equipment::files().filter(|_| kind == Dataset::Vcdb);
        for table in kind.files().iter().copied().chain(extra) {
            if matches_table(name, table) {
                return Some((kind, table));
            }
        }
    }
    None
}

#[derive(Default)]
struct Tables {
    kind: Option<Dataset>,
    names: BTreeSet<&'static str>,
    dates: BTreeSet<String>,
}

impl Tables {
    fn add(
        &mut self,
        kind: Dataset,
        table: &'static str,
        filename: &str,
        reader: impl Read,
        output: Option<&Path>,
    ) -> Result<()> {
        ensure!(self.kind.get_or_insert(kind)==&kind,"This selection contains multiple datasets. Choose their individual ZIP files or folders.");
        ensure!(
            self.names.insert(table),
            "More than one {table} was found. Choose a single release."
        );
        if let Some(date) = date_in_name(filename) {
            self.dates.insert(date);
        }
        let mut reader = BufReader::new(reader.take(MAX_TABLE_BYTES + 1));
        let mut prefix = Vec::new();
        for _ in 0..2 {
            let n = reader
                .by_ref()
                .take(131_073)
                .read_until(b'\n', &mut prefix)?;
            ensure!(
                n > 0 && n <= 131_072,
                "{table} needs a header and usable data rows."
            );
        }
        let sample = std::str::from_utf8(&prefix)
            .with_context(|| format!("Cannot read {table} as UTF-8 ASCII data."))?;
        let mut lines = sample.trim_start_matches('\u{feff}').lines();
        let header = lines
            .next()
            .unwrap_or_default()
            .split('|')
            .map(|s| s.trim().trim_matches('"'))
            .collect::<Vec<_>>();
        let first = lines.next().unwrap_or_default();
        let required = columns(table);
        for col in required.iter().copied().chain(equipment::columns(table)) {
            ensure!(
                header.iter().any(|s| s.eq_ignore_ascii_case(col)),
                "{table} is missing the {col} column."
            );
        }
        ensure!(
            !first.trim().is_empty() && first.contains('|'),
            "{table} has no data rows."
        );
        if let Some(dir) = output {
            use std::io::Write;
            let mut dest = File::create(dir.join(table))?;
            dest.write_all(&prefix)?;
            let total = prefix.len() as u64 + io::copy(&mut reader, &mut dest)?;
            ensure!(total <= MAX_TABLE_BYTES, "{table} exceeds 2 GiB.");
        }
        Ok(())
    }
}

fn columns(table: &str) -> &'static [&'static str] {
    match table {
        "BaseVehicle.txt" => &["BaseVehicleID", "YearID", "MakeID", "ModelID"],
        "Vehicle.txt" => &["VehicleID", "BaseVehicleID", "SubmodelID", "RegionID"],
        "EngineConfig.txt" => &[
            "EngineConfigID",
            "EngineDesignationID",
            "EngineVINID",
            "ValvesID",
            "EngineBaseID",
            "FuelTypeID",
            "AspirationID",
            "CylinderHeadTypeID",
            "EngineVersionID",
        ],
        "VehicleToEngineConfig.txt" => &["VehicleID", "EngineConfigID"],
        TRANSMISSION_LINK => &["VehicleID", "TransmissionID"],
        "Parts.txt" => &["PartTerminologyID", "PartTerminologyName"],
        "Positions.txt" => &["PositionID"],
        "CodeMaster.txt" => &["PartTerminologyID", "PositionID"],
        "Qualifier.txt" => &["QualifierID", "QualifierText"],
        _ => &[],
    }
}

pub fn normalize_date(s: &str) -> Option<String> {
    let input = s.trim();
    let digits = match input.as_bytes() {
        [_, _, _, _, b'-', _, _, b'-', _, _] => input.replace('-', ""),
        [..] if input.len() == 8 => input.to_owned(),
        _ => return None,
    };
    if digits.len() != 8
        || digits.starts_with("0000")
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let date = time::Date::from_calendar_date(
        digits[..4].parse().ok()?,
        time::Month::try_from(digits[4..6].parse::<u8>().ok()?).ok()?,
        digits[6..].parse().ok()?,
    )
    .ok()?;
    Some(date.to_string())
}

pub(crate) fn date_in_name(name: &str) -> Option<String> {
    let bytes = name.as_bytes();
    let mut dates = name
        .match_indices(|c: char| c.is_ascii_digit())
        .filter(|(offset, _)| *offset == 0 || !bytes[offset - 1].is_ascii_digit())
        .filter_map(|(start, _)| {
            let length = if bytes.get(start + 4) == Some(&b'-') {
                10
            } else {
                8
            };
            let end = start + length;
            if bytes.get(end).is_some_and(u8::is_ascii_digit) {
                return None;
            }
            normalize_date(name.get(start..end)?)
        });
    let first = dates.next()?;
    dates.all(|d| d == first).then_some(first)
}
