//! Exercise the production frontend and native commands inside a real webview.
//! This is a separate test executable. The application never ships the script.
use anyhow::{ensure, Context, Result};
use std::sync::{Arc, Mutex};
use tauri::{webview::PageLoadEvent, Listener, Manager};

fn main() -> Result<()> {
    let temp = tempfile::Builder::new()
        .prefix("fitment-smoke-")
        .tempdir()?;
    let id = format!(
        "com.fitment.smoke.{}",
        temp.path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase()
    );
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures")
        .canonicalize()?;
    let export = temp.path().join("sample.csv");
    let broken = temp.path().join("broken.xml");
    std::fs::write(&broken, "<ACES version=\"4.2\"><App>")?;
    let args = serde_json::json!({
        "inputs":(["vcdb","pcdb","qdb"].map(|kind|fixtures.join("refdb-mini").join(kind))),
        "original":fixtures.join("examples/brake-pads.xml"),
        "corrected":fixtures.join("examples/brake-pads-corrected.xml"),
        "broken":broken,
        "export":export,
    });
    let script = format!("({})({args});", include_str!("verify_desktop.js"));
    let mut context = tauri::generate_context!();
    context.config_mut().identifier.clone_from(&id);
    let window = &mut context.config_mut().app.windows[0];
    window.visible = false;
    window.background_throttling = Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    let app = fitment_desktop_lib::builder()
        .on_page_load(move |webview, event| {
            if event.event() == PageLoadEvent::Finished {
                if let Err(error) = webview.eval(&script) {
                    eprintln!("Could not start the native test: {error}");
                    webview.app_handle().exit(1);
                }
            }
        })
        .build(context)?;
    let folder = app.path().app_data_dir()?;
    ensure!(
        folder.file_name() == Some(std::ffi::OsStr::new(&id)) && !folder.exists(),
        "Expected a fresh test-only app data folder."
    );
    let message = Arc::new(Mutex::new(None));
    let result = Arc::clone(&message);
    let handle = app.handle().clone();
    app.listen("fitment-smoke-stage", |event| {
        eprintln!("Native check: {}", event.payload())
    });
    app.listen("fitment-smoke-complete", move |event| {
        *result.lock().unwrap() = Some(event.payload().to_owned());
        handle.exit(0);
    });
    let watchdog = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(45));
        watchdog.exit(2);
    });
    let status = app.run_return(|_, _| {});
    if folder.is_dir() {
        std::fs::remove_dir_all(&folder)?;
    }
    let data = message
        .lock()
        .unwrap()
        .take()
        .context("No response from Fitment. Build the frontend before running this test.")?;
    let report: serde_json::Value = serde_json::from_str(&data)?;
    ensure!(
        status == 0 && report["ok"] == true,
        "Desktop check failed: {data}"
    );
    let csv = std::fs::read_to_string(export)?;
    ensure!(
        csv.contains("BP-205")
            && csv.contains("Missing vehicle")
            && !csv.contains("<App")
            && !csv.contains("fixtures/"),
        "Unexpected supplier handoff."
    );
    println!("Native desktop verified: {data}");
    Ok(())
}
