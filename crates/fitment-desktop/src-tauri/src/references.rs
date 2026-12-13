use crate::commands::{data_folder, lock, worker, Cmd};
use crate::state::{AppSettings, AppState};
use anyhow::{ensure, Context, Result};
use fitment_core::{
    coverage::{reference_dates, ReferenceDate},
    parser::read_header,
};
use fitment_refdb::{inspect_source, install_set, DatasetInfo, RefDb, SourceInfo};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
pub struct Activation {
    settings: AppSettings,
    datasets: Vec<DatasetInfo>,
}

fn configured(settings: &AppSettings) -> Result<Vec<DatasetInfo>> {
    let path = settings.references()
        .context("Set up Enhanced with Vehicles (VCdb), Parts (PCdb) and Qualifiers (Qdb), or run Basic instead.")?;
    RefDb::open_read_only(path)?.require_complete()
}

fn activate(
    settings: &mut AppSettings,
    folder: &Path,
    path: PathBuf,
    datasets: Vec<DatasetInfo>,
) -> Result<Activation> {
    let mut next = settings.clone();
    next.refdb_path = path.to_string_lossy().into_owned();
    if &next != settings {
        next.save(folder)?;
        *settings = next.clone();
    }
    Ok(Activation {
        settings: next,
        datasets,
    })
}

#[tauri::command]
pub async fn preview_references(
    state: State<'_, AppState>,
    file: PathBuf,
) -> Cmd<Vec<ReferenceDate>> {
    let settings = lock(&state.settings)?.clone();
    worker(move || {
        let data = configured(&settings)?;
        let header = read_header(&file)
            .context("Cannot read the catalog header. Choose a complete ACES XML export.")?;
        Ok(reference_dates(&header, &data))
    })
    .await
}

#[tauri::command]
pub async fn reference_status(state: State<'_, AppState>) -> Cmd<Vec<DatasetInfo>> {
    let settings = lock(&state.settings)?.clone();
    worker(move || configured(&settings)).await
}

#[tauri::command]
pub async fn inspect_reference(path: PathBuf) -> Cmd<SourceInfo> {
    worker(move || inspect_source(&path)).await
}

#[tauri::command]
pub async fn install_references(
    app: AppHandle,
    inputs: Vec<PathBuf>,
    retain: bool,
) -> Cmd<Activation> {
    let folder = data_folder(&app)?;
    worker(move || {
        let state = app.state::<AppState>();
        let _updating = state
            .reference_update
            .try_lock()
            .ok()
            .context("An import is already running.")?;
        let source = lock(&state.settings)
            .map_err(anyhow::Error::msg)?
            .references();
        let previous = if retain { source.as_deref() } else { None };
        let target = folder.join("references.duckdb");
        let datasets = install_set(&target, previous, &inputs)?;
        let mut settings = lock(&state.settings).map_err(anyhow::Error::msg)?;
        activate(&mut settings, &folder, target, datasets)
    })
    .await
}

#[tauri::command]
pub async fn connect_references(app: AppHandle, path: PathBuf) -> Cmd<Activation> {
    let folder = data_folder(&app)?;
    worker(move || {
        ensure!(
            path.is_file(),
            "Choose an existing Fitment reference database."
        );
        let state = app.state::<AppState>();
        let _updating = state
            .reference_update
            .try_lock()
            .ok()
            .context("An import is already running.")?;
        let datasets = RefDb::open_read_only(&path)?.require_complete()?;
        let mut settings = lock(&state.settings).map_err(anyhow::Error::msg)?;
        activate(&mut settings, &folder, path, datasets)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Runs;
    use crate::validation::{execute, ValidateRequest};
    use fitment_core::Mode;

    fn fixture(file: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures")
            .join(file)
    }

    #[test]
    fn imported_set_survives_restart_and_checks_the_same_file_as_the_cli() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("references.duckdb");
        let inputs = ["vcdb", "pcdb", "qdb"].map(|kind| fixture("refdb-mini").join(kind));
        let data = install_set(&target, None, &inputs).unwrap();
        let mut settings = AppSettings::default();
        activate(&mut settings, dir.path(), target.clone(), data).unwrap();
        let restarted = AppSettings::load(dir.path()).unwrap();
        let data = configured(&restarted).unwrap();
        assert_eq!(data.len(), 3);
        let file = fixture("examples/brake-pads-corrected.xml");
        let dates = reference_dates(&read_header(&file).unwrap(), &data);
        assert_eq!(dates.len(), 3);
        let req = ValidateRequest {
            id: "check".into(),
            file: file.clone(),
            mode: Mode::Enhanced,
            sample: None,
            compare: false,
            dates: Some(dates),
        };
        let run = Runs::default().start("check", false).unwrap();
        let result = execute(req, restarted, &run, |_| {}).unwrap();
        let cli = fitment_app::validate(fitment_app::ValidateParams {
            mode: Mode::Enhanced,
            file: file.clone(),
            refdb: Some(target),
            severity: "all".into(),
            suppress: None,
            threads: None,
            fail_fast: false,
        })
        .unwrap();
        let cli = fitment_app::build_report(&file, cli, true);
        assert_eq!(cli.coverage.checked.len(), 8);
        assert_eq!(
            serde_json::to_value(&*result.review.report).unwrap(),
            serde_json::to_value(cli).unwrap()
        );
    }
}
