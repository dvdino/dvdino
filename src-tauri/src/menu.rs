//! Меню диска в програмі: перегляд для сторінки Menu editor і підготовка фото для фону.
//! Саме малювання — у крейті `dvdino-menu`, тут лише те, що потребує FFmpeg чи файлів.

use crate::tools;
use dvdino_menu::{After, Button, Menu};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::SystemTime;
use tiny_skia::Pixmap;

/// Меню, як його надсилає інтерфейс.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MenuRequest {
    #[serde(flatten)]
    pub menu: Menu,
    /// Фото для фону (будь-який формат, який читає FFmpeg); якщо немає — колір `preset`.
    pub picture: Option<String>,
    pub after: After,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MenuPreview {
    /// Кадр 720×540 як `data:image/png;base64,…`.
    pub png: String,
    pub buttons: Vec<Button>,
    pub columns: usize,
}

/// Обрізає фото під кадр 4:3 (720×540) і зберігає як PNG.
pub fn prepare_picture(dir: Option<&Path>, src: &Path, out: &Path) -> Result<(), String> {
    let ffmpeg = tools::resolve(dir, "ffmpeg").ok_or("FFmpeg not found")?;
    let o = tools::command(&ffmpeg)
        .args(["-hide_banner", "-nostdin", "-y", "-i"])
        .arg(src)
        .args([
            "-vf",
            "scale=720:540:force_original_aspect_ratio=increase,crop=720:540,format=rgba",
            "-frames:v",
            "1",
            "-update",
            "1",
        ])
        .arg(out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't start FFmpeg: {e}"))?;
    if !o.status.success() || !out.is_file() {
        let err = String::from_utf8_lossy(&o.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        return Err(format!("Couldn't read the picture ({last})"));
    }
    Ok(())
}

/// Останнє підготовлене фото: шлях, час зміни файлу і сам кадр.
static PICTURE: Mutex<Option<(PathBuf, Option<SystemTime>, Pixmap)>> = Mutex::new(None);

/// Фото для фону (з кешем, щоб перегляд не запускав FFmpeg на кожну зміну).
pub fn load_picture(dir: Option<&Path>, src: &str) -> Result<Pixmap, String> {
    let src = PathBuf::from(src);
    if !src.is_file() {
        return Err(format!("Picture not found: {}", src.display()));
    }
    let mtime = std::fs::metadata(&src).and_then(|m| m.modified()).ok();
    if let Ok(g) = PICTURE.lock() {
        if let Some((p, t, pm)) = g.as_ref() {
            if *p == src && *t == mtime {
                return Ok(pm.clone());
            }
        }
    }
    let tmp = std::env::temp_dir().join("DVDino");
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let out = tmp.join(format!("menu-picture-{}.png", std::process::id()));
    prepare_picture(dir, &src, &out)?;
    let pm = Pixmap::load_png(&out).map_err(|e| format!("Couldn't read the picture: {e}"));
    let _ = std::fs::remove_file(&out);
    let pm = pm?;
    if let Ok(mut g) = PICTURE.lock() {
        *g = Some((src, mtime, pm.clone()));
    }
    Ok(pm)
}

/// Меню з підсвіченою кнопкою — так, як його покаже телевізор.
pub fn preview(dir: Option<&Path>, req: &MenuRequest, selected: Option<usize>, pressed: bool) -> Result<MenuPreview, String> {
    let lay = dvdino_menu::layout(&req.menu)?;
    let pic = match &req.picture {
        Some(p) => Some(load_picture(dir, p)?),
        None => None,
    };
    let pm = dvdino_menu::render_preview(&req.menu, &lay, pic.as_ref(), selected, pressed);
    Ok(MenuPreview { png: dvdino_menu::png_data_url(&pm)?, columns: lay.columns, buttons: lay.buttons })
}
