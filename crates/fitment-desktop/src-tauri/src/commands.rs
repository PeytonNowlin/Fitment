use crate::state::{path_buf, AppSettings, AppState, StoredValidation, STORE_PATH};
use fitment_app::{
    build_report, diff_files, format_diff, format_report, import_refdb as app_import_refdb,
    load_suppressions_text, page_findings, refdb_stats, save_suppressions_text, validate,
    FindingsPage, ImportPaths, ValidateParams,
};
use fitment_core::ValidationSummary;
use fitment_report::OutputFormat;
use serde::Deserialize;
use tauri::{AppHandle, State};

#[derive(Debug, Deserialize)]
pub struct FindingsQuery {
    pub offset: usize,
    pub limit: usize,
    pub rule_id: Option<String>,
    pub app_id: Option<String>,
    pub message_contains: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct ImportRequest {
    pub refdb: String,
    pub vcdb_dir: Option<String>,
    pub pcdb_dir: Option<String>,
    pub qdb_dir: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ValidateRequest {
    #[serde(default)]
    pub mode: fitment_core::Mode,
    pub file: String,
    pub refdb: Option<String>,
    pub severity: String,
    pub suppress: Option<String>,
    pub threads: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct DiffRequest {
    pub old: String,
    pub new: String,
}

fn load_settings_from_store(app: &AppHandle) -> AppSettings {
    use tauri_plugin_store::StoreExt;
    let default = AppSettings::default();
    let Ok(store) = app.store(STORE_PATH) else {
        return default;
    };
    store
        .get("settings")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or(default)
}

async fn persist_settings(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    use tauri_plugin_store::StoreExt;
    let store = app.store(STORE_PATH).map_err(|e| e.to_string())?;
    store.set(
        "settings",
        serde_json::to_value(settings).map_err(|e| e.to_string())?,
    );
    store.save().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_settings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let stored = load_settings_from_store(&app);
    *state.settings.lock().map_err(|e| e.to_string())? = stored.clone();
    Ok(stored)
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<(), String> {
    *state.settings.lock().map_err(|e| e.to_string())? = settings.clone();
    persist_settings(&app, &settings).await
}

#[tauri::command]
pub async fn refdb_status(path: String) -> Result<fitment_app::RefdbStats, String> {
    refdb_stats(path_buf(&path).as_path()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_import_refdb(req: ImportRequest) -> Result<(), String> {
    let paths = ImportPaths {
        refdb: path_buf(&req.refdb),
        vcdb_dir: req.vcdb_dir.as_deref().map(path_buf),
        pcdb_dir: req.pcdb_dir.as_deref().map(path_buf),
        qdb_dir: req.qdb_dir.as_deref().map(path_buf),
    };
    tauri::async_runtime::spawn_blocking(move || app_import_refdb(paths))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_validate(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ValidateRequest,
) -> Result<ValidationSummary, String> {
    let settings = {
        let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
        settings.last_aces_file = Some(req.file.clone());
        settings.clone()
    };
    persist_settings(&app, &settings).await?;
    *state.settings.lock().map_err(|e| e.to_string())? = settings;

    let file = path_buf(&req.file);
    let file_for_report = file.clone();
    let refdb = req.refdb.as_deref().map(path_buf);
    let suppress = req.suppress.as_deref().map(path_buf);
    let severity = req.severity;
    let threads = req.threads;

    let result = tauri::async_runtime::spawn_blocking(move || {
        validate(ValidateParams {
            mode: req.mode,
            file,
            refdb,
            severity,
            suppress,
            threads,
            fail_fast: false,
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let summary = result.summary.clone();
    let report = build_report(file_for_report.as_path(), result, true);

    *state.last_validation.lock().map_err(|e| e.to_string())? = Some(StoredValidation {
        report,
        summary: summary.clone(),
    });

    Ok(summary)
}

#[tauri::command]
pub fn get_last_summary(state: State<'_, AppState>) -> Result<Option<ValidationSummary>, String> {
    let guard = state.last_validation.lock().map_err(|e| e.to_string())?;
    Ok(guard.as_ref().map(|v| v.summary.clone()))
}

#[tauri::command]
pub fn get_findings_page(
    state: State<'_, AppState>,
    query: FindingsQuery,
) -> Result<FindingsPage, String> {
    let guard = state.last_validation.lock().map_err(|e| e.to_string())?;
    let Some(stored) = guard.as_ref() else {
        return Ok(FindingsPage {
            total: 0,
            offset: 0,
            limit: query.limit,
            items: vec![],
        });
    };
    Ok(page_findings(
        &stored.report.findings,
        query.offset,
        query.limit,
        query.rule_id.as_deref(),
        query.app_id.as_deref(),
        query.message_contains.as_deref(),
    ))
}

#[tauri::command]
pub fn export_report(state: State<'_, AppState>, req: ExportRequest) -> Result<(), String> {
    let guard = state.last_validation.lock().map_err(|e| e.to_string())?;
    let stored = guard.as_ref().ok_or("no validation results to export")?;
    let format = OutputFormat::parse(&req.format)
        .ok_or_else(|| format!("unknown format '{}'", req.format))?;
    let body = format_report(&stored.report, format).map_err(|e| e.to_string())?;
    std::fs::write(&req.path, body).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn run_diff(state: State<'_, AppState>, req: DiffRequest) -> Result<String, String> {
    let old = path_buf(&req.old);
    let new = path_buf(&req.new);
    let json = tauri::async_runtime::spawn_blocking(move || {
        let diff = diff_files(old, new)?;
        format_diff(&diff)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    *state.last_diff_json.lock().map_err(|e| e.to_string())? = Some(json.clone());
    Ok(json)
}

#[tauri::command]
pub fn load_suppressions(path: String) -> Result<String, String> {
    load_suppressions_text(path_buf(&path).as_path()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_diff_json(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let guard = state.last_diff_json.lock().map_err(|e| e.to_string())?;
    let json = guard.as_ref().ok_or("no diff results to save")?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn save_suppressions(path: String, content: String) -> Result<(), String> {
    save_suppressions_text(path_buf(&path).as_path(), &content).map_err(|e| e.to_string())
}
