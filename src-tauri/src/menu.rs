//! Меню диска в програмі: перегляд для сторінки Menu editor, підготовка фото для фону
//! і кадрів для меню глав. Саме малювання — у крейті `dvdino-menu`, тут лише те,
//! що потребує FFmpeg чи файлів.

use crate::tools;
use dvdino_menu::{Assets, Doc, Page, Problem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::SystemTime;
use tiny_skia::Pixmap;

/// Меню, як його надсилає інтерфейс.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MenuRequest {
    pub doc: Doc,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub key: String,
    pub name: String,
    pub kind: dvdino_menu::PageKind,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MenuPreview {
    /// Кадр 720×540 як `data:image/png;base64,…`.
    pub png: String,
    /// Показана сторінка: що де стоїть, кнопки, стрілки.
    pub page: Page,
    /// Усі сторінки меню в порядку на диску.
    pub pages: Vec<PageInfo>,
    /// Перевірки всіх сторінок.
    pub problems: Vec<Problem>,
}

fn last_line(stderr: &[u8]) -> String {
    let err = String::from_utf8_lossy(stderr);
    err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
}

fn temp_dir() -> Result<PathBuf, String> {
    let tmp = std::env::temp_dir().join("DVDino");
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    Ok(tmp)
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
        return Err(format!("Couldn't read the picture ({})", last_line(&o.stderr)));
    }
    Ok(())
}

type PictureCache = HashMap<PathBuf, (Option<SystemTime>, Pixmap)>;
static PICTURES: Mutex<Option<PictureCache>> = Mutex::new(None);

/// Фото для фону (з кешем, щоб перегляд не запускав FFmpeg на кожну зміну).
pub fn load_picture(dir: Option<&Path>, src: &str) -> Result<Pixmap, String> {
    let src = PathBuf::from(src);
    if !src.is_file() {
        return Err(format!("Picture not found: {}", src.display()));
    }
    let mtime = std::fs::metadata(&src).and_then(|m| m.modified()).ok();
    if let Ok(g) = PICTURES.lock() {
        if let Some((t, pm)) = g.as_ref().and_then(|m| m.get(&src)) {
            if *t == mtime {
                return Ok(pm.clone());
            }
        }
    }
    let out = temp_dir()?.join(format!("menu-picture-{}.png", std::process::id()));
    prepare_picture(dir, &src, &out)?;
    let pm = Pixmap::load_png(&out).map_err(|e| format!("Couldn't read the picture: {e}"));
    let _ = std::fs::remove_file(&out);
    let pm = pm?;
    if let Ok(mut g) = PICTURES.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() > 8 {
            m.clear();
        }
        m.insert(src, (mtime, pm.clone()));
    }
    Ok(pm)
}

/// Розмір кадру для кнопки глави (4:3, як кадр диска).
const THUMB_W: u32 = 288;
const THUMB_H: u32 = 216;

/// Звідки брати кадр: трохи після початку глави, бо на самому початку часто чорний екран.
pub fn thumb_time(at: f64, duration: f64) -> f64 {
    if duration > at + 4.0 {
        at + 2.0
    } else {
        at
    }
}

/// Витягує один кадр відео в PNG 288×216 (з чорними смугами, якщо пропорції інші).
pub fn extract_frame(dir: Option<&Path>, src: &Path, at: f64, out: &Path) -> Result<(), String> {
    let ffmpeg = tools::resolve(dir, "ffmpeg").ok_or("FFmpeg not found")?;
    let vf = format!(
        "scale=iw*sar:ih,scale={THUMB_W}:{THUMB_H}:force_original_aspect_ratio=decrease,pad={THUMB_W}:{THUMB_H}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,format=rgba"
    );
    let o = tools::command(&ffmpeg)
        .args(["-hide_banner", "-nostdin", "-y", "-ss", &format!("{at:.3}"), "-i"])
        .arg(src)
        .args(["-vf", &vf, "-frames:v", "1", "-update", "1"])
        .arg(out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't start FFmpeg: {e}"))?;
    if !o.status.success() || !out.is_file() {
        return Err(format!("Couldn't take a frame from the video ({})", last_line(&o.stderr)));
    }
    Ok(())
}

type ThumbCache = HashMap<(PathBuf, u64), Pixmap>;
static THUMBS: Mutex<Option<ThumbCache>> = Mutex::new(None);

/// Кадр із відео (з кешем). Якщо кадр узяти не вдалося — `None`, і в меню буде сірий прямокутник.
fn thumbnail(dir: Option<&Path>, src: &Path, at: f64) -> Option<Pixmap> {
    let key = (src.to_path_buf(), (at * 1000.0).round() as u64);
    if let Ok(g) = THUMBS.lock() {
        if let Some(p) = g.as_ref().and_then(|m| m.get(&key)) {
            return Some(p.clone());
        }
    }
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = temp_dir().ok()?.join(format!("menu-thumb-{}-{n}.png", std::process::id()));
    let r = extract_frame(dir, src, at, &out).ok().and_then(|_| Pixmap::load_png(&out).ok());
    let _ = std::fs::remove_file(&out);
    let pm = r?;
    if let Ok(mut g) = THUMBS.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() > 400 {
            m.clear();
        }
        m.insert(key, pm.clone());
    }
    Some(pm)
}

/// Готує фото й кадри для сторінок. Кадри беруться паралельно (кілька FFmpeg одразу).
pub fn load_assets(dir: Option<&Path>, doc: &Doc, pages: &[&Page]) -> Result<Assets, String> {
    let mut a = Assets::default();
    let mut want: Vec<(usize, f64)> = Vec::new();
    for p in pages {
        let (pic, thumbs) = p.needs();
        if let Some(pic) = pic {
            if let std::collections::hash_map::Entry::Vacant(e) = a.pictures.entry(pic) {
                let pm = load_picture(dir, e.key())?;
                e.insert(pm);
            }
        }
        for t in thumbs {
            if !want.iter().any(|w| dvdino_menu::thumb_key(w.0, w.1) == dvdino_menu::thumb_key(t.0, t.1)) {
                want.push(t);
            }
        }
    }
    let jobs: Vec<(usize, f64, PathBuf, f64)> = want
        .into_iter()
        .filter_map(|(v, at)| {
            let vr = doc.videos.get(v)?;
            (!vr.path.is_empty()).then(|| (v, at, PathBuf::from(&vr.path), thumb_time(at, vr.duration)))
        })
        .collect();
    let results: Vec<((usize, f64), Option<Pixmap>)> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .chunks(jobs.len().div_ceil(4).max(1))
            .map(|chunk| s.spawn(move || chunk.iter().map(|(v, at, p, t)| ((*v, *at), thumbnail(dir, p, *t))).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    for ((v, at), pm) in results {
        if let Some(pm) = pm {
            a.thumbs.insert(dvdino_menu::thumb_key(v, at), pm);
        }
    }
    Ok(a)
}

/// Сторінка `key` з підсвіченою кнопкою — так, як її покаже телевізор.
/// Якщо такої сторінки вже немає — перша.
pub fn preview(dir: Option<&Path>, req: &MenuRequest, key: &str, selected: Option<usize>, pressed: bool) -> Result<MenuPreview, String> {
    let doc = &req.doc;
    let pages = dvdino_menu::expand(doc)?;
    let problems = dvdino_menu::check(&pages);
    // Якщо такої сторінки глав уже немає (глав поменшало) — перша сторінка глав того самого відео.
    let prefix = key.rsplit_once(':').filter(|_| key.starts_with("c:")).map(|(a, _)| format!("{a}:"));
    let i = pages
        .iter()
        .position(|p| p.key == key)
        .or_else(|| prefix.and_then(|pre| pages.iter().position(|p| p.key.starts_with(&pre))))
        .unwrap_or(0);
    let page = &pages[i];
    let assets = load_assets(dir, doc, &[page])?;
    let hl = dvdino_menu::parse_hex(&doc.highlight).unwrap_or(dvdino_menu::LIME);
    let pm = dvdino_menu::render_preview(page, doc.look, hl, &assets, selected, pressed);
    let infos = pages.iter().map(|p| PageInfo { key: p.key.clone(), name: p.name.clone(), kind: p.kind.clone() }).collect();
    Ok(MenuPreview { png: dvdino_menu::png_data_url(&pm)?, page: page.clone(), pages: infos, problems })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_time_skips_black_start() {
        assert_eq!(thumb_time(0.0, 600.0), 2.0);
        assert_eq!(thumb_time(300.0, 600.0), 302.0);
        assert_eq!(thumb_time(0.0, 3.0), 0.0);
    }
}
