use crate::files::{require_type, write_atomically};
use crate::state::{AppSettings, AppState};
use crate::validation::{execute, export, ValidateRequest};
use anyhow::{ensure, Context};
use fitment_app::review::{Page, Query, Summary};
use fitment_core::diff::DiffEntry;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State};

pub type Cmd<T> = Result<T, String>;

pub fn lock<T>(mutex: &Mutex<T>) -> Cmd<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| "Restart Fitment to recover the session.".into())
}

pub fn data_folder(app: &AppHandle) -> Cmd<PathBuf> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

pub async fn worker<T: Send + 'static>(
    task: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Cmd<T> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| format!("This operation could not finish. {e}"))?
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> Cmd<AppSettings> {
    let settings = AppSettings::load(&data_folder(&app)?).map_err(|e| e.to_string())?;
    *lock(&state.settings)? = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: AppSettings) -> Cmd<()> {
    let _updating = state
        .reference_update
        .try_lock()
        .map_err(|_| "Please wait for the import to finish.")?;
    let mut current = lock(&state.settings)?;
    if settings.refdb_path != current.refdb_path && !settings.refdb_path.is_empty() {
        return Err("Connect a verified database under Reference data.".into());
    }
    if settings.suppress_path != current.suppress_path {
        if let Some(path) = &settings.suppress_path {
            ignore_file(Path::new(path)).map_err(|e| e.to_string())?;
            fitment_core::suppress::load_suppressions(path).map_err(|e| format!("{e:#}"))?;
        }
    }
    settings
        .save(&data_folder(&app)?)
        .map_err(|e| format!("{e:#}"))?;
    *current = settings;
    Ok(())
}

#[derive(Serialize)]
pub struct Completion {
    id: String,
    #[serde(flatten)]
    summary: Summary,
}

#[tauri::command]
pub async fn run_validate(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ValidateRequest,
) -> Cmd<Completion> {
    let settings = lock(&state.settings)?.clone();
    let run = lock(&state.runs)?
        .start(&req.id, req.compare)
        .map_err(|e| e.to_string())?;
    let task = run.clone();
    let result = worker(move || {
        let stored = execute(req, settings, &task, |p| {
            let _ = app.emit("validation-progress", serde_json::json!({
                "id":task.id, "stage":p.stage, "percent":p.percent, "applications":p.applications,
            }));
        })?;
        let summary = stored.review.summary();
        Ok((Arc::new(stored), summary))
    })
    .await;
    let complete = result.as_ref().ok().map(|(saved, _)| saved.clone());
    lock(&state.runs)?
        .finish(&run, complete)
        .map_err(|e| e.to_string())?;
    Ok(Completion {
        id: run.id.clone(),
        summary: result?.1,
    })
}

#[tauri::command]
pub fn cancel_validate(state: State<'_, AppState>, id: String) -> Cmd<()> {
    lock(&state.runs)?.cancel(&id);
    Ok(())
}

#[tauri::command]
pub fn forget_validation(state: State<'_, AppState>) -> Cmd<()> {
    lock(&state.runs)?.forget();
    Ok(())
}

#[tauri::command]
pub async fn get_issues(state: State<'_, AppState>, id: String, query: Query) -> Cmd<Page> {
    let saved = lock(&state.runs)?.get(&id).map_err(|e| e.to_string())?;
    worker(move || Ok(saved.review.page(&query))).await
}

#[tauri::command]
pub async fn get_snippet(
    state: State<'_, AppState>,
    id: String,
    index: usize,
    related: bool,
) -> Cmd<String> {
    let saved = lock(&state.runs)?.get(&id).map_err(|e| e.to_string())?;
    worker(move || saved.snippet(index, related)).await
}

#[derive(Debug, Deserialize)]
pub struct ExportRequest {
    id: String,
    format: String,
    path: PathBuf,
}

#[tauri::command]
pub async fn export_report(state: State<'_, AppState>, req: ExportRequest) -> Cmd<()> {
    let saved = lock(&state.runs)?.get(&req.id).map_err(|e| e.to_string())?;
    worker(move || export(&saved, &req.format, &req.path)).await
}

#[tauri::command]
pub fn copy_text(state: State<'_, AppState>, text: String) -> Cmd<()> {
    let mut clipboard = lock(&state.clipboard)?;
    if clipboard.is_none() {
        *clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
    }
    clipboard
        .as_mut()
        .ok_or("Clipboard unavailable.")?
        .set_text(text)
        .map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
pub struct DiffRequest {
    old: PathBuf,
    new: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct DiffSummary {
    added: usize,
    removed: usize,
    modified: usize,
}

#[tauri::command]
pub async fn run_diff(state: State<'_, AppState>, req: DiffRequest) -> Cmd<DiffSummary> {
    *lock(&state.diff)? = None;
    let diff = worker(move || {
        require_type(&req.old, &["xml"])?;
        require_type(&req.new, &["xml"])?;
        ensure!(req.old != req.new, "Choose two different catalog exports.");
        fitment_app::diff_files(req.old, req.new)
    })
    .await?;
    let summary = DiffSummary {
        added: diff.added.len(),
        removed: diff.removed.len(),
        modified: diff.modified.len(),
    };
    *lock(&state.diff)? = Some(Arc::new(diff));
    Ok(summary)
}

#[derive(Serialize)]
pub struct DiffPage {
    items: Vec<DiffEntry>,
    matched: usize,
}

#[tauri::command]
pub async fn diff_page(
    state: State<'_, AppState>,
    kind: String,
    search: String,
    offset: usize,
) -> Cmd<DiffPage> {
    let diff = lock(&state.diff)?
        .clone()
        .ok_or("Compare two catalogs first.")?;
    worker(move || {
        let group = match kind.as_str() {
            "added" => &diff.added,
            "removed" => &diff.removed,
            "modified" => &diff.modified,
            _ => anyhow::bail!("Choose a change type."),
        };
        let query = search.trim().to_lowercase();
        let mut page = DiffPage {
            items: Vec::new(),
            matched: 0,
        };
        for item in group {
            if query.is_empty()
                || item
                    .part
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&query)
                || item.app_id.to_lowercase().contains(&query)
                || item
                    .base_vehicle_id
                    .is_some_and(|v| v.to_string().contains(&query))
            {
                if page.matched >= offset && page.items.len() < 25 {
                    page.items.push(item.clone());
                }
                page.matched += 1;
            }
        }
        Ok(page)
    })
    .await
}

#[tauri::command]
pub fn forget_diff(state: State<'_, AppState>) -> Cmd<()> {
    *lock(&state.diff)? = None;
    Ok(())
}

#[tauri::command]
pub async fn save_diff_json(state: State<'_, AppState>, path: PathBuf) -> Cmd<()> {
    let diff = lock(&state.diff)?
        .clone()
        .ok_or("Compare two catalogs first.")?;
    worker(move || {
        require_type(&path, &["json"])?;
        write_atomically(&path, |w| {
            serde_json::to_writer_pretty(w, &*diff)?;
            Ok(())
        })
    })
    .await
}

fn ignore_file(path: &Path) -> anyhow::Result<()> {
    if path
        .file_name()
        .is_some_and(|name| name == ".fitment-ignore")
    {
        return Ok(());
    }
    require_type(path, &["fitment-ignore", "txt"])
}

#[tauri::command]
pub async fn load_suppressions(path: PathBuf) -> Cmd<String> {
    worker(move || {
        ignore_file(&path)?;
        ensure!(
            path.metadata().context("Cannot open this file.")?.len() <= 2 * 1024 * 1024,
            "Choose an exclusions file under 2 MB."
        );
        fitment_app::load_suppressions_text(&path)
    })
    .await
}

#[tauri::command]
pub async fn save_suppressions(path: PathBuf, content: String) -> Cmd<()> {
    worker(move || {
        ignore_file(&path)?;
        fitment_core::suppress::parse_suppressions(&content)?;
        write_atomically(&path, |w| {
            w.write_all(content.as_bytes())?;
            Ok(())
        })
    })
    .await
}
