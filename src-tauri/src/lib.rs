mod tools;

use serde::Serialize;
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    os: &'static str,
    arch: &'static str,
    tools_dir: Option<String>,
}

/// Перевіряє, чи на місці вбудовані консольні інструменти (FFmpeg, dvdauthor…).
#[tauri::command]
async fn check_tools(app: tauri::AppHandle) -> Vec<tools::ToolStatus> {
    let dir = tools::tools_dir(&app);
    // Запуск зовнішніх програм — у фоновому потоці, щоб інтерфейс не підвисав.
    tauri::async_runtime::spawn_blocking(move || tools::check_all(dir.as_deref()))
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        tools_dir: tools::tools_dir(&app).map(|p| p.display().to_string()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title("DVDino");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![check_tools, app_info])
        .run(tauri::generate_context!())
        .expect("DVDino не змогла запуститися");
}
