mod commands;
mod state;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::refdb_status,
            commands::run_import_refdb,
            commands::run_validate,
            commands::get_findings_page,
            commands::get_last_summary,
            commands::export_report,
            commands::run_diff,
            commands::save_diff_json,
            commands::load_suppressions,
            commands::save_suppressions,
        ])
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                std::fs::create_dir_all(&dir)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running Fitment desktop");
}
