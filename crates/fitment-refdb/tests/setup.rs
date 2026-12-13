use fitment_refdb::{inspect_source, install_set, Dataset, RefDb};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::{write::SimpleFileOptions, ZipWriter};

fn mini(kind: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/refdb-mini")
        .join(kind)
}

fn archive(root: &Path, kind: &str, date: &str) -> PathBuf {
    let dest = root.join(format!("download-{kind}.zip"));
    let mut zip = ZipWriter::new(File::create(&dest).unwrap());
    for item in fs::read_dir(mini(kind)).unwrap() {
        let entry = item.unwrap();
        zip.start_file(
            format!("nested/{}_{}", date, entry.file_name().to_string_lossy()),
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(&fs::read(entry.path()).unwrap()).unwrap();
    }
    zip.finish().unwrap();
    dest
}

#[test]
fn zipped_drops_or_folders_make_a_complete_reusable_local_set() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("user's data");
    fs::create_dir(&dir).unwrap();
    let vc = archive(&dir, "vcdb", "20260129");
    let pc = archive(&dir, "pcdb", "20260129");
    let q = archive(&dir, "qdb", "20260129");
    let destination = dir.join("complete.duckdb");
    assert_eq!(inspect_source(&vc).unwrap().kind, Dataset::Vcdb);
    assert_eq!(inspect_source(&mini("pcdb")).unwrap().kind, Dataset::Pcdb);
    assert_eq!(
        inspect_source(&q).unwrap().release.as_deref(),
        Some("2026-01-29")
    );
    assert!(install_set(&destination, None, &[vc.clone(), pc.clone(), pc.clone()]).is_err());
    assert!(!destination.exists());
    for mask in 0..7 {
        let subset: Vec<_> = [&vc, &pc, &q]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, p)| p.clone())
            .collect();
        assert!(install_set(&destination, None, &subset).is_err());
        assert!(!destination.exists());
    }
    let info = install_set(&destination, None, &[q.clone(), vc, pc]).unwrap();
    assert_eq!(info.len(), 3);
    assert_eq!(info[0].release.as_deref(), Some("2026-01-29"));
    {
        let reopened = RefDb::open_read_only(&destination).unwrap();
        assert_eq!(reopened.require_complete().unwrap(), info);
    }
    let replacement = archive(&dir, "qdb", "20260228");
    let updated = install_set(&destination, Some(&destination), &[replacement]).unwrap();
    assert_eq!(updated[0], info[0]);
    assert_eq!(updated[1], info[1]);
    assert_eq!(updated[2].release.as_deref(), Some("2026-02-28"));
    let invalid = dir.join("bad-update");
    fs::create_dir(&invalid).unwrap();
    fs::write(
        invalid.join("Qualifier.txt"),
        "QualifierID|QualifierText\n17|Example\n17|Another\n",
    )
    .unwrap();
    assert!(install_set(&destination, Some(&destination), &[invalid]).is_err());
    let reopened = RefDb::open_read_only(&destination).unwrap();
    assert_eq!(reopened.require_complete().unwrap(), updated);
    assert!(reopened.load_lookup().unwrap().qualifier_exists(10));
    assert!(q.exists());
}

#[test]
fn inspection_rejects_ambiguous_missing_corrupt_and_empty_tables() {
    let root = tempfile::tempdir().unwrap();
    let empty = root.path().join("not-an-archive.zip");
    fs::write(&empty, b"").unwrap();
    assert!(inspect_source(&empty).is_err());
    let dir = root.path().join("pcdb");
    fs::create_dir(&dir).unwrap();
    fs::copy(
        mini("pcdb").join("Positions.txt"),
        dir.join("20260129_Positions.txt"),
    )
    .unwrap();
    assert!(inspect_source(&dir).is_err());
    fs::copy(
        mini("pcdb").join("CodeMaster.txt"),
        dir.join("20260129_CodeMaster.txt"),
    )
    .unwrap();
    let part = dir.join("20260129_Parts.txt");
    fs::write(&part, "PartTerminologyID|PartTerminologyName\n").unwrap();
    assert!(inspect_source(&dir).is_err());
    fs::write(&part, "Wrong|Columns\n123|Example\n").unwrap();
    assert!(inspect_source(&dir).is_err());
    fs::copy(mini("pcdb").join("Parts.txt"), &part).unwrap();
    assert_eq!(
        inspect_source(&dir).unwrap().release.as_deref(),
        Some("2026-01-29")
    );
    fs::copy(&part, dir.join("Parts.txt")).unwrap();
    assert!(inspect_source(&dir).is_err());
    fs::remove_file(dir.join("Parts.txt")).unwrap();
    fs::rename(part, dir.join("20260228_Parts.txt")).unwrap();
    assert!(inspect_source(&dir).is_err());
}

#[test]
fn partial_folder_update_does_not_drop_the_previous_qualifiers() {
    let db = RefDb::open_in_memory().unwrap();
    fitment_refdb::import_qdb(&db, mini("qdb")).unwrap();
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("Qualifier.txt"),
        "QualifierID|QualifierText\n14|one\n15|too|many\n",
    )
    .unwrap();
    assert!(fitment_refdb::import_qdb(&db, root.path()).is_err());
    assert!(db.load_lookup().unwrap().qualifier_exists(10));
}

#[test]
fn folders_with_undated_tables_do_not_infer_release_from_parent_path() {
    let root = tempfile::tempdir().unwrap();
    let output = root.path().join("20221231/set.duckdb");
    let complete = install_set(&output, None, &[mini("vcdb"), mini("qdb"), mini("pcdb")]).unwrap();
    assert!(complete.iter().all(|data| data.release.is_none()));
}

fn copy_drop(root: &Path, kind: &str) -> PathBuf {
    let dir = root.join(kind);
    fs::create_dir(&dir).unwrap();
    for entry in fs::read_dir(mini(kind)).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    dir
}

#[test]
fn reject_broken_links_even_when_other_rows_are_usable() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("working.duckdb");
    let original = install_set(&path, None, &[mini("vcdb"), mini("pcdb"), mini("qdb")]).unwrap();
    for (kind, file, extra) in [
        ("vcdb", "Vehicle.txt", "2|8555|1|1"),
        ("vcdb", "VehicleToEngineConfig.txt", "1|8555"),
        ("vcdb", "VehicleToTransmission.txt", "8555|300"),
        ("pcdb", "CodeMaster.txt", "2|1|1|500|8555|01/01/2020"),
        ("pcdb", "CodeMaster.txt", "2|1|1|8555|1|01/01/2020"),
    ] {
        let replacement = tempfile::tempdir().unwrap();
        let folder = copy_drop(replacement.path(), kind);
        let mut table = fs::OpenOptions::new()
            .append(true)
            .open(folder.join(file))
            .unwrap();
        writeln!(table, "{extra}").unwrap();
        let err = install_set(&path, Some(&path), &[folder]).expect_err(file);
        assert!(format!("{err:#}").contains(file), "{err:#}");
        assert_eq!(
            RefDb::open_read_only(&path)
                .unwrap()
                .require_complete()
                .unwrap(),
            original
        );
    }
    // Check legacy sets too, before any catalog rows are processed.
    let db = RefDb::open(&path).unwrap();
    db.with_conn(|conn| {
        conn.execute("INSERT INTO vehicle_to_engine_config VALUES (1,8555)", [])?;
        Ok(())
    })
    .unwrap();
    assert!(db.require_complete().is_err());
}

#[test]
fn vehicle_options_with_a_missing_configuration_cannot_silently_drop_rows() {
    let root = tempfile::tempdir().unwrap();
    let folder = copy_drop(root.path(), "vcdb");
    fs::write(
        folder.join("VehicleToBedConfig.txt"),
        "VehicleID|BedConfigID\n1|1\n1|2\n",
    )
    .unwrap();
    fs::write(
        folder.join("BedConfig.txt"),
        "BedConfigID|BedTypeID|BedLengthID\n1|10|30\n",
    )
    .unwrap();
    let db = RefDb::open_in_memory().unwrap();
    let err = fitment_refdb::import_vcdb(&db, &folder).expect_err("Missing BedConfig 2");
    assert!(format!("{err:#}").contains("BedConfig"));
    assert_eq!(db.count_table("base_vehicle").unwrap(), 0);
}

#[test]
fn cli_imports_check_all_table_dates_and_ignore_filename_case() {
    let root = tempfile::tempdir().unwrap();
    let folder = copy_drop(root.path(), "pcdb");
    fs::rename(
        folder.join("Parts.txt"),
        folder.join("2026-01-29_PARTS.txt"),
    )
    .unwrap();
    fs::rename(
        folder.join("Positions.txt"),
        folder.join("20260129_Positions.txt"),
    )
    .unwrap();
    let db = RefDb::open_in_memory().unwrap();
    fitment_refdb::import_pcdb(&db, &folder).unwrap();
    assert_eq!(
        Dataset::Pcdb.release(&db.meta().unwrap()).as_deref(),
        Some("2026-01-29")
    );
    fs::rename(
        folder.join("CodeMaster.txt"),
        folder.join("20260202_CodeMaster.txt"),
    )
    .unwrap();
    assert!(fitment_refdb::import_pcdb(&db, &folder).is_err());
    assert_eq!(
        Dataset::Pcdb.release(&db.meta().unwrap()).as_deref(),
        Some("2026-01-29")
    );
    assert!(inspect_source(&folder).is_err());
}

#[test]
fn only_unambiguous_calendar_dates_are_usable_for_comparison() {
    use fitment_refdb::normalize_date;
    for invalid in [
        "20-260129",
        "2026--01-29",
        "-20260129",
        "20260229",
        "2026-1-029",
        "00000101",
    ] {
        assert_eq!(normalize_date(invalid), None, "{invalid}");
    }
    assert_eq!(normalize_date(" 20240229 ").as_deref(), Some("2024-02-29"));
    let root = tempfile::tempdir().unwrap();
    let zip = archive(root.path(), "vcdb", "2026-01-29");
    assert_eq!(
        inspect_source(&zip).unwrap().release.as_deref(),
        Some("2026-01-29")
    );
}
