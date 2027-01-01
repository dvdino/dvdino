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
    /// Для рухомого меню — шари, з яких редактор сам складає анімацію.
    pub motion: Option<MotionPreview>,
    /// Скільки секунд рухомих меню на всьому диску (для розрахунку місця).
    pub moving_secs: f64,
}

/// Шари рухомого меню для перегляду: фон, кадри свого відео й написи з підсвіткою.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MotionPreview {
    /// Фон 720×540 без затемнення й написів (PNG).
    pub base: String,
    /// Кадри свого відео (JPEG 360×270), `fps` кадрів на секунду; порожньо — фон нерухомий.
    pub frames: Vec<String>,
    pub fps: f32,
    /// Написи, кнопки й підсвічена кнопка на прозорому тлі (PNG 720×540).
    pub overlay: String,
    /// Колір підсвітки для анімацій.
    pub highlight: String,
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

type VideoCache = HashMap<(PathBuf, u64), Pixmap>;
static VIDEO_FRAMES: Mutex<Option<VideoCache>> = Mutex::new(None);

/// Кадр свого відео-фону в момент `at`, обрізаний під 720×540 (з кешем).
pub fn video_frame(dir: Option<&Path>, src: &str, at: f64) -> Result<Pixmap, String> {
    let key = (PathBuf::from(src), (at.max(0.0) * 1000.0).round() as u64);
    if let Some(p) = VIDEO_FRAMES.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&key).cloned())) {
        return Ok(p);
    }
    if !Path::new(src).is_file() {
        return Err(format!("Video not found: {src}"));
    }
    let ffmpeg = tools::resolve(dir, "ffmpeg").ok_or("FFmpeg not found")?;
    let out = temp_dir()?.join(format!("menu-video-{}.png", std::process::id()));
    let o = tools::command(&ffmpeg)
        .args(["-hide_banner", "-nostdin", "-y", "-ss", &format!("{:.3}", at.max(0.0)), "-i", src])
        .args(["-vf", "scale=iw*sar:ih,scale=720:540:force_original_aspect_ratio=increase,crop=720:540,format=rgba", "-frames:v", "1", "-update", "1"])
        .arg(&out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't start FFmpeg: {e}"))?;
    let pm = if o.status.success() { Pixmap::load_png(&out).map_err(|e| e.to_string()) } else { Err(last_line(&o.stderr)) };
    let _ = std::fs::remove_file(&out);
    let pm = pm.map_err(|e| format!("Couldn't take a frame from the background video ({e})"))?;
    if let Ok(mut g) = VIDEO_FRAMES.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() > 16 {
            m.clear();
        }
        m.insert(key, pm.clone());
    }
    Ok(pm)
}

const PREVIEW_FPS: f32 = 4.0;
type StripCache = HashMap<(PathBuf, u64, u8), Vec<String>>;
static STRIPS: Mutex<Option<StripCache>> = Mutex::new(None);

/// Кадри відрізка свого відео для перегляду в редакторі: 4 кадри на секунду, 360×270 JPEG.
fn video_strip(dir: Option<&Path>, src: &str, start: f64, secs: u8) -> Result<Vec<String>, String> {
    let key = (PathBuf::from(src), (start.max(0.0) * 1000.0).round() as u64, secs);
    if let Some(v) = STRIPS.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(&key).cloned())) {
        return Ok(v);
    }
    let ffmpeg = tools::resolve(dir, "ffmpeg").ok_or("FFmpeg not found")?;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = temp_dir()?.join(format!("menu-strip-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let vf = format!("fps={PREVIEW_FPS},scale=iw*sar:ih,scale=360:270:force_original_aspect_ratio=increase,crop=360:270");
    let o = tools::command(&ffmpeg)
        .args(["-hide_banner", "-nostdin", "-y", "-ss", &format!("{:.3}", start.max(0.0)), "-t", &secs.to_string(), "-i", src])
        .args(["-an", "-vf", &vf, "-q:v", "6"])
        .arg(out.join("f%03d.jpg"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't start FFmpeg: {e}"));
    let mut names: Vec<PathBuf> = std::fs::read_dir(&out).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    names.sort();
    let frames: Vec<String> = names
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .map(|b| format!("data:image/jpeg;base64,{}", dvdino_menu::base64(&b)))
        .collect();
    let _ = std::fs::remove_dir_all(&out);
    let o = o?;
    if frames.is_empty() {
        return Err(format!("Couldn't read the background video ({})", last_line(&o.stderr)));
    }
    if let Ok(mut g) = STRIPS.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() > 4 {
            m.clear();
        }
        m.insert(key, frames.clone());
    }
    Ok(frames)
}

/// Готує фото й кадри для сторінок. Кадри беруться паралельно (кілька FFmpeg одразу).
pub fn load_assets(dir: Option<&Path>, doc: &Doc, pages: &[&Page]) -> Result<Assets, String> {
    let mut a = Assets::default();
    let mut want: Vec<(usize, f64)> = Vec::new();
    for p in pages {
        if let Some(v) = p.bg.video_path() {
            if !a.video_frames.contains_key(v) {
                a.video_frames.insert(v.to_string(), video_frame(dir, v, p.bg.video_start)?);
            }
        }
        let (pics, thumbs) = p.needs();
        for pic in pics {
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
            (!vr.path.is_empty() && at <= vr.duration).then(|| (v, at, PathBuf::from(&vr.path), at))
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
    let motion = if page.bg.moving() {
        let mut over = dvdino_menu::render_overlay(page, &assets);
        if let Some(b) = selected.filter(|b| *b < page.buttons.len()) {
            let fill = if pressed { dvdino_menu::select_rgb(hl) } else { hl };
            let sub = dvdino_menu::render_subpicture(page, doc.look, fill, dvdino_menu::H as u32, Some(b));
            over.draw_pixmap(0, 0, sub.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        let frames = match page.bg.video_path() {
            Some(v) => video_strip(dir, v, page.bg.video_start, page.bg.loop_len() as u8)?,
            None => Vec::new(),
        };
        Some(MotionPreview {
            base: dvdino_menu::png_data_url(&dvdino_menu::render_base(page, &assets))?,
            frames,
            fps: PREVIEW_FPS,
            overlay: dvdino_menu::png_data_url(&over)?,
            highlight: format!("#{:02X}{:02X}{:02X}", hl[0], hl[1], hl[2]),
        })
    } else {
        None
    };
    let moving_secs = pages.iter().filter(|p| p.bg.moving()).map(|p| f64::from(p.bg.loop_len())).sum();
    Ok(MenuPreview { png: dvdino_menu::png_data_url(&pm)?, page: page.clone(), pages: infos, problems, motion, moving_secs })
}

#[cfg(test)]
mod tests {
    // Кадр беремо трохи після початку глави, бо на самому початку часто чорний екран.
    #[test]
    fn frame_time_skips_black_start() {
        assert_eq!(dvdino_menu::thumb_time(0.0, 600.0), 2.0);
        assert_eq!(dvdino_menu::thumb_time(300.0, 600.0), 302.0);
        assert_eq!(dvdino_menu::thumb_time(0.0, 3.0), 0.0);
    }
}
