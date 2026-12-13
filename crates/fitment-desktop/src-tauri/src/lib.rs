mod commands;
mod files;
mod references;
mod state;
mod validation;

#[cfg(test)]
mod tests;

use state::AppState;
use tauri::Manager;

pub fn builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            references::reference_status,
            references::inspect_reference,
            references::install_references,
            references::connect_references,
            references::preview_references,
            commands::run_validate,
            commands::cancel_validate,
            commands::forget_validation,
            commands::get_issues,
            commands::get_snippet,
            commands::copy_text,
            commands::export_report,
            commands::run_diff,
            commands::diff_page,
            commands::forget_diff,
            commands::save_diff_json,
            commands::load_suppressions,
            commands::save_suppressions,
        ])
        .setup(|app| {
            std::fs::create_dir_all(app.path().app_data_dir()?)?;
            Ok(())
        })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    builder()
        .run(tauri::generate_context!())
        .expect("error running Fitment desktop");
}
