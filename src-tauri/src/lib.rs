mod dvd;
mod job;
mod media;
mod menu;
mod tools;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    os: &'static str,
    arch: &'static str,
    tools_dir: Option<String>,
}

/// Стан збірки: чи вона йде і як її скасувати.
#[derive(Default)]
struct BuildState {
    cancel: Mutex<Option<Arc<AtomicBool>>>,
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProbeResult {
    path: String,
    info: Option<media::VideoInfo>,
    default_chapters: u32,
    error: Option<String>,
}

/// Читає відеофайли: тривалість, кадр, звук і превʼю.
#[tauri::command]
async fn probe_videos(app: tauri::AppHandle, paths: Vec<String>) -> Vec<ProbeResult> {
    let dir = tools::tools_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| match media::probe(dir.as_deref(), &p) {
                Ok(i) => ProbeResult { default_chapters: dvd::default_chapters(i.duration), info: Some(i), path: p, error: None },
                Err(e) => ProbeResult { path: p, info: None, default_chapters: 1, error: Some(e) },
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// Скільки займе диск і який буде бітрейт.
#[tauri::command]
fn plan_disc(durations: Vec<f64>, disc: dvd::DiscType, quality: dvd::Quality, menu_seconds: Option<f64>) -> dvd::Plan {
    dvd::plan_with_menus(&durations, disc, quality, menu_seconds.unwrap_or(0.0))
}

/// Сторінка меню з підсвіченою кнопкою для Menu editor (той самий малюнок, що піде на диск).
#[tauri::command]
async fn menu_preview(
    app: tauri::AppHandle,
    menu: menu::MenuRequest,
    page: String,
    selected: Option<usize>,
    pressed: bool,
) -> Result<menu::MenuPreview, String> {
    let dir = tools::tools_dir(&app);
    tauri::async_runtime::spawn_blocking(move || menu::preview(dir.as_deref(), &menu, &page, selected, pressed))
        .await
        .map_err(|e| e.to_string())?
}

/// Шрифти, встановлені на комп'ютері (для своїх шрифтів у меню).
#[tauri::command]
async fn list_fonts() -> Vec<dvdino_menu::InstalledFont> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        if cfg!(windows) {
            dirs.push(std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts"));
            if let Ok(l) = std::env::var("LOCALAPPDATA") {
                dirs.push(std::path::PathBuf::from(l).join("Microsoft\\Windows\\Fonts"));
            }
        } else {
            dirs.push("/usr/share/fonts".into());
            dirs.push("/usr/local/share/fonts".into());
            if let Ok(h) = std::env::var("HOME") {
                dirs.push(std::path::PathBuf::from(&h).join(".local/share/fonts"));
                dirs.push(std::path::PathBuf::from(h).join(".fonts"));
            }
        }
        let refs: Vec<&std::path::Path> = dirs.iter().map(|d| d.as_path()).collect();
        dvdino_menu::installed_fonts(&refs)
    })
    .await
    .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DriveInfo {
    id: String,
    letter: String,
    name: String,
    /// none | unsupported | dvd
    media: &'static str,
    kind: Option<String>,
    dual_layer: bool,
    rewritable: bool,
    blank: bool,
    free_bytes: u64,
}

#[tauri::command]
async fn list_drives() -> Result<Vec<DriveInfo>, String> {
    let list = tauri::async_runtime::spawn_blocking(dvdino_imapi::list_drives)
        .await
        .map_err(|e| e.to_string())??;
    Ok(list
        .into_iter()
        .map(|d| {
            let mut x = DriveInfo {
                id: d.id,
                letter: d.letter,
                name: d.name,
                media: "none",
                kind: None,
                dual_layer: false,
                rewritable: false,
                blank: false,
                free_bytes: 0,
            };
            match d.media {
                dvdino_imapi::Media::None => {}
                dvdino_imapi::Media::Unsupported { kind } => {
                    x.media = "unsupported";
                    x.kind = Some(kind);
                }
                dvdino_imapi::Media::Dvd { kind, dual_layer, rewritable, blank, free_bytes } => {
                    x.media = "dvd";
                    x.kind = Some(kind);
                    x.dual_layer = dual_layer;
                    x.rewritable = rewritable;
                    x.blank = blank;
                    x.free_bytes = free_bytes;
                }
            }
            x
        })
        .collect())
}

/// Запускає збірку у фоні. Хід роботи приходить подіями
/// `build-progress`, `build-log` і наприкінці `build-done`.
#[tauri::command]
fn start_build(app: tauri::AppHandle, state: tauri::State<BuildState>, req: job::BuildRequest) -> Result<(), String> {
    let mut slot = state.cancel.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("A build is already running".into());
    }
    job::validate(&req)?;
    let cancel = Arc::new(AtomicBool::new(false));
    *slot = Some(cancel.clone());
    drop(slot);

    let dir = tools::tools_dir(&app);
    let emitter = app.clone();
    let report: job::Reporter = Arc::new(move |e| {
        let _ = match e {
            job::Event::Progress(p) => emitter.emit("build-progress", p),
            job::Event::Log(l) => emitter.emit("build-log", l),
        };
    });
    std::thread::spawn(move || {
        let done = job::run(dir, req, cancel, report);
        if let Some(st) = app.try_state::<BuildState>() {
            if let Ok(mut s) = st.cancel.lock() {
                *s = None;
            }
        }
        let _ = app.emit("build-done", done);
    });
    Ok(())
}

#[tauri::command]
fn cancel_build(state: tauri::State<BuildState>) {
    if let Ok(s) = state.cancel.lock() {
        if let Some(c) = s.as_ref() {
            c.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(BuildState::default())
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title("DVDino");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_tools,
            app_info,
            probe_videos,
            plan_disc,
            menu_preview,
            list_fonts,
            list_drives,
            start_build,
            cancel_build
        ])
        .run(tauri::generate_context!())
        .expect("DVDino couldn't start");
}
