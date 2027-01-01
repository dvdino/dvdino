//! Збірка диска: перекодування → структура DVD → ISO / запис.
//! Працює у фоновому потоці й повідомляє про хід роботи через `Reporter`.

use crate::dvd::{self, AuthorTitle, DiscType, Quality, Standard};
use crate::menu::{self, MenuRequest};
use crate::tools;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BuildVideo {
    pub path: String,
    pub name: String,
    pub duration: f64,
    pub chapters: u32,
    pub has_audio: bool,
    /// Свої початки глав (секунди), якщо людина їх змінила в редакторі меню.
    #[serde(default)]
    pub marks: Option<Vec<f64>>,
}

impl BuildVideo {
    /// Початки глав цього відео: свої (виправлені, якщо треба) або кожні 5 хвилин.
    pub fn marks(&self) -> Vec<f64> {
        match &self.marks {
            Some(m) if !m.is_empty() => dvd::clean_marks(m, self.duration),
            _ => dvd::chapter_marks(self.duration, self.chapters),
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Output {
    /// Записати на диск у приводі.
    #[serde(rename_all = "camelCase")]
    Disc { drive_id: String, verify: bool, also_iso: Option<String> },
    /// Зберегти ISO-образ у файл.
    Iso { path: String },
    /// Зберегти папку з VIDEO_TS.
    Folder { path: String },
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    pub name: String,
    pub videos: Vec<BuildVideo>,
    pub standard: Standard,
    pub disc: DiscType,
    pub quality: Quality,
    pub output: Output,
    /// Меню диска; якщо немає — відео грають одне за одним, як на етапі 2.
    #[serde(default)]
    pub menu: Option<MenuRequest>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Encode,
    Menu,
    Author,
    Iso,
    Burn,
    Verify,
}

impl Step {
    fn weight(self, disc: bool) -> f64 {
        match self {
            Step::Encode => {
                if disc {
                    65.0
                } else {
                    85.0
                }
            }
            Step::Menu => 2.0,
            Step::Author => 5.0,
            Step::Iso => 10.0,
            Step::Burn => 25.0,
            Step::Verify => 5.0,
        }
    }
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub steps: Vec<Step>,
    pub step: Step,
    /// Загальний відсоток 0–100.
    pub percent: f64,
    /// Відсоток поточного кроку 0–100.
    pub step_percent: f64,
    /// Номер відео (з 1) під час перекодування.
    pub item: usize,
    pub items: usize,
    pub item_name: String,
    /// Скільки секунд минуло від початку.
    pub elapsed: f64,
    /// Орієнтовно скільки ще секунд (якщо вже можна оцінити).
    pub remaining: Option<f64>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub ok: bool,
    pub cancelled: bool,
    pub error: Option<String>,
    /// Що саме створено (шлях до ISO чи папки), якщо є.
    pub output: Option<String>,
}

pub enum Event {
    Progress(Progress),
    Log(String),
}

pub type Reporter = Arc<dyn Fn(Event) + Send + Sync>;

struct Ctx {
    dir: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
    report: Reporter,
    steps: Vec<Step>,
    disc: bool,
    started: Instant,
    items: usize,
}

impl Ctx {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    fn log(&self, s: impl Into<String>) {
        (self.report)(Event::Log(s.into()));
    }
    fn progress(&self, step: Step, step_pct: f64, item: usize, item_name: &str) {
        let total: f64 = self.steps.iter().map(|s| s.weight(self.disc)).sum();
        let mut done = 0.0;
        for s in &self.steps {
            if *s == step {
                done += s.weight(self.disc) * step_pct.clamp(0.0, 100.0) / 100.0;
                break;
            }
            done += s.weight(self.disc);
        }
        let percent = (done / total * 100.0).clamp(0.0, 100.0);
        let elapsed = self.started.elapsed().as_secs_f64();
        let remaining = (percent > 2.0 && elapsed > 10.0).then_some(elapsed * (100.0 - percent) / percent);
        (self.report)(Event::Progress(Progress {
            steps: self.steps.clone(),
            step,
            percent,
            step_percent: step_pct.clamp(0.0, 100.0),
            item,
            items: self.items,
            item_name: item_name.to_string(),
            elapsed,
            remaining,
        }));
    }
    fn check(&self) -> Result<(), String> {
        if self.cancelled() {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }
}

pub const CANCELLED: &str = "Cancelled";

/// Тимчасова папка збірки; видаляється, щойно збірка завершилася (і з помилкою теж).
struct WorkDir(PathBuf);
impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn steps_for(o: &Output, with_menu: bool) -> Vec<Step> {
    let mut v = vec![Step::Encode];
    if with_menu {
        v.push(Step::Menu);
    }
    v.push(Step::Author);
    match o {
        Output::Folder { .. } => v,
        Output::Iso { .. } => {
            v.push(Step::Iso);
            v
        }
        Output::Disc { verify, also_iso, .. } => {
            if also_iso.is_some() {
                v.push(Step::Iso);
            }
            v.push(Step::Burn);
            if *verify {
                v.push(Step::Verify);
            }
            v
        }
    }
}

/// Запускає програму й передає кожен рядок її виводу (stdout і stderr) у `on_line`.
/// Скасування зупиняє процес.
fn run_lines(ctx: &Ctx, mut cmd: std::process::Command, mut on_line: impl FnMut(&str)) -> Result<Vec<String>, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start the program: {e}"))?;
    // stderr читаємо в окремому потоці, щоб жоден канал не заблокувався.
    let tail = Arc::new(Mutex::new(Vec::<String>::new()));
    let err = child.stderr.take().map(|s| {
        let tail = tail.clone();
        let report = ctx.report.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                let line = line.trim_end().to_string();
                if line.is_empty() {
                    continue;
                }
                report(Event::Log(line.clone()));
                let mut t = tail.lock().unwrap();
                t.push(line);
                if t.len() > 40 {
                    t.remove(0);
                }
            }
        })
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if ctx.cancelled() {
                let _ = child.kill();
                break;
            }
            on_line(&line);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(h) = err {
        let _ = h.join();
    }
    ctx.check()?;
    let tail = tail.lock().unwrap().clone();
    if status.success() {
        Ok(tail)
    } else {
        let last = tail.iter().rev().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default();
        Err(format!("exit code {:?}: {}", status.code(), last))
    }
}

fn encode(ctx: &Ctx, work: &Path, req: &BuildRequest, kbps: u32) -> Result<Vec<String>, String> {
    let ffmpeg = tools::resolve(ctx.dir.as_deref(), "ffmpeg").ok_or("FFmpeg not found")?;
    let total: f64 = req.videos.iter().map(|v| v.duration).sum::<f64>().max(1.0);
    let mut before = 0.0;
    let mut files = Vec::new();
    for (i, v) in req.videos.iter().enumerate() {
        ctx.check()?;
        let file = format!("t{:02}.mpg", i + 1);
        let out = work.join(&file);
        ctx.log(format!("— Converting {} of {}: {}", i + 1, req.videos.len(), v.name));
        ctx.progress(Step::Encode, before / total * 100.0, i + 1, &v.name);
        let args = dvd::ffmpeg_args(&v.path, &out.to_string_lossy(), req.standard, kbps, v.has_audio);
        let mut cmd = tools::command(&ffmpeg);
        cmd.args(&args);
        let mut last_emit = Instant::now();
        run_lines(ctx, cmd, |line| {
            if let Some(t) = dvd::parse_progress_line(line) {
                if last_emit.elapsed().as_millis() >= 400 {
                    last_emit = Instant::now();
                    let pos = before + t.min(v.duration);
                    ctx.progress(Step::Encode, pos / total * 100.0, i + 1, &v.name);
                }
            }
        })
        .map_err(|e| format!("Couldn't convert “{}” ({e})", v.name))?;
        before += v.duration;
        files.push(file);
    }
    ctx.progress(Step::Encode, 100.0, req.videos.len(), "");
    Ok(files)
}

/// Меню з тими самими главами й файлами, що підуть на диск.
fn disc_doc(req: &BuildRequest, m: &MenuRequest) -> Result<dvdino_menu::Doc, String> {
    let mut doc = m.doc.clone();
    if doc.videos.len() != req.videos.len() {
        return Err("The menu doesn't match the videos. Open the Menu editor and check it".into());
    }
    for (d, v) in doc.videos.iter_mut().zip(&req.videos) {
        d.path = v.path.clone();
        d.duration = v.duration;
        // Позначки глав беремо з відео, а назви й свої кадри — з меню (за номером глави).
        let old = std::mem::take(&mut d.chapters);
        d.chapters = v
            .marks()
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                let o = old.get(i);
                dvdino_menu::Chapter {
                    at,
                    name: o.map(|c| c.name.clone()).unwrap_or_default(),
                    thumb_at: o.and_then(|c| c.thumb_at),
                    picture: o.and_then(|c| c.picture.clone()),
                }
            })
            .collect();
    }
    Ok(doc)
}

/// Робить меню: для кожної сторінки фон і підсвітку (PNG), нерухомий кадр MPEG-2 (FFmpeg)
/// і кнопки (spumux). Повертає сторінки й імена готових файлів меню в робочій папці.
fn build_menu(ctx: &Ctx, work: &Path, req: &BuildRequest, m: &MenuRequest) -> Result<(Vec<dvdino_menu::Page>, Vec<String>), String> {
    let ffmpeg = tools::resolve(ctx.dir.as_deref(), "ffmpeg").ok_or("FFmpeg not found")?;
    let spumux = tools::resolve(ctx.dir.as_deref(), "spumux").ok_or("spumux not found")?;
    ctx.log("— Building the disc menu");
    ctx.progress(Step::Menu, 0.0, 0, "");
    let doc = disc_doc(req, m)?;
    let pages = dvdino_menu::expand(&doc)?;
    let h = req.standard.height();
    let hl = dvdino_menu::parse_hex(&doc.highlight).unwrap_or(dvdino_menu::LIME);
    let sel = dvdino_menu::select_rgb(hl);
    let n = pages.len();
    let mut vobs = Vec::with_capacity(n);
    for (i, page) in pages.iter().enumerate() {
        ctx.check()?;
        ctx.log(format!("  menu {} of {n}: {}", i + 1, page.name));
        let assets = menu::load_assets(ctx.dir.as_deref(), &doc, &[page])?;
        let (bg, hlp, selp, xml, mpg, spu) = (
            format!("menu{i}_bg.png"),
            format!("menu{i}_hl.png"),
            format!("menu{i}_sel.png"),
            format!("menu{i}.xml"),
            format!("menu{i}.mpg"),
            format!("menu{i}_spu.mpg"),
        );
        let save = |pm: tiny_skia::Pixmap, name: &str| pm.save_png(work.join(name)).map_err(|e| format!("Couldn't save {name}: {e}"));
        save(dvdino_menu::render_background(page, &assets, h), &bg)?;
        save(dvdino_menu::render_subpicture(page, doc.look, hl, h, None), &hlp)?;
        save(dvdino_menu::render_subpicture(page, doc.look, sel, h, None), &selp)?;
        std::fs::write(work.join(&xml), dvdino_menu::spumux_xml(page, h, &hlp, &selp)).map_err(|e| format!("Couldn't write {xml}: {e}"))?;

        if page.bg.moving() {
            let on_frame = |f: f64| ctx.progress(Step::Menu, (i as f64 + f) / n as f64 * 100.0, 0, "");
            encode_motion(ctx, &ffmpeg, work, page, &assets, hl, req.standard, &mpg, on_frame)?;
        } else {
            let mut cmd = tools::command(&ffmpeg);
            cmd.current_dir(work).args(dvd::menu_ffmpeg_args(&bg, &mpg, req.standard));
            run_lines(ctx, cmd, |_| {}).map_err(|e| format!("Couldn't make the menu video ({e})"))?;
        }

        // spumux читає MPEG зі stdin і пише результат у stdout.
        let input = std::fs::File::open(work.join(&mpg)).map_err(|e| e.to_string())?;
        let output = std::fs::File::create(work.join(&spu)).map_err(|e| e.to_string())?;
        let mut cmd = tools::command(&spumux);
        cmd.current_dir(work).args(["-m", "dvd", "-s", "0", &xml]);
        cmd.env("VIDEO_FORMAT", if req.standard == Standard::Pal { "PAL" } else { "NTSC" });
        run_redirect(ctx, cmd, input, output).map_err(|e| format!("spumux couldn't add the menu buttons ({e})"))?;
        let len = std::fs::metadata(work.join(&spu)).map(|m| m.len()).unwrap_or(0);
        if len < 10_000 {
            return Err("spumux finished, but the menu file is empty".into());
        }
        let _ = std::fs::remove_file(work.join(&mpg));
        vobs.push(spu);
        ctx.progress(Step::Menu, (i + 1) as f64 / n as f64 * 100.0, 0, "");
    }
    Ok((pages, vobs))
}

/// Рухоме меню: кадр за кадром малюємо фон (своє відео, фото чи готовий фон) з анімацією
/// й написами поверх і віддаємо FFmpeg. Петля замкнена: анімації повторюються рівно за її
/// довжину, а своє відео в кінці плавно перетікає в початок.
#[allow(clippy::too_many_arguments)]
fn encode_motion(
    ctx: &Ctx,
    ffmpeg: &Path,
    work: &Path,
    page: &dvdino_menu::Page,
    assets: &dvdino_menu::Assets,
    hl: [u8; 3],
    std: Standard,
    mpg: &str,
    on_frame: impl Fn(f64),
) -> Result<(), String> {
    use std::io::{Read, Write};
    let bg = &page.bg;
    let fps = std.fps();
    let mut secs = f64::from(bg.loop_len());
    let video = bg.video_path().map(str::to_string);
    let mut audio = None;
    let mut start = bg.video_start.max(0.0);
    if let Some(v) = &video {
        let info = crate::media::probe(ctx.dir.as_deref(), v).map_err(|e| format!("Couldn't read the menu background video: {e}"))?;
        if start > info.duration - 1.0 {
            start = 0.0;
        }
        secs = secs.min((info.duration - start).max(1.0));
        if bg.sound && info.has_audio {
            audio = Some(dvd::MenuAudio { src: v.clone(), start });
        }
    }
    let n = (secs * fps).round().max(2.0) as usize;
    let secs = n as f64 / fps;
    // Плавна петля: перша секунда відео змішується з секундою після кінця відрізка.
    let fade = if video.is_some() && bg.smooth { (fps.round() as usize).min(n / 3) } else { 0 };
    if let Some(a) = audio.as_mut() {
        a.start = start + fade as f64 / fps;
    }
    let m = dvdino_menu::Motion::new(bg, hl);
    let overlay = dvdino_menu::render_overlay(page, assets);
    let still = dvdino_menu::render_base(page, assets);
    ctx.log(format!("  moving menu: {secs:.1} s, {n} frames"));

    let mut enc = tools::command(ffmpeg);
    enc.current_dir(work).args(dvd::menu_motion_args(mpg, std, secs, audio.as_ref()));
    let mut enc = enc.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Couldn't start FFmpeg: {e}"))?;
    let tail = Arc::new(Mutex::new(Vec::<String>::new()));
    let err_thread = enc.stderr.take().map(|s| {
        let tail = tail.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                let mut t = tail.lock().unwrap();
                t.push(line);
                if t.len() > 20 {
                    t.remove(0);
                }
            }
        })
    });
    let mut dec = match &video {
        Some(v) => {
            let mut c = tools::command(ffmpeg);
            c.args(dvd::menu_video_decode_args(v, start, secs + fade as f64 / fps + 0.5, std));
            Some(c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("Couldn't start FFmpeg: {e}"))?)
        }
        None => None,
    };
    let size = tiny_skia::IntSize::from_wh(720, 540).expect("розмір");
    let frame_len = 720 * 540 * 4;
    let mut last: Option<tiny_skia::Pixmap> = None;
    let mut next_src = |dec: &mut Option<std::process::Child>| -> tiny_skia::Pixmap {
        if let Some(out) = dec.as_mut().and_then(|d| d.stdout.as_mut()) {
            let mut buf = vec![0u8; frame_len];
            if out.read_exact(&mut buf).is_ok() {
                if let Some(p) = tiny_skia::Pixmap::from_vec(buf, size) {
                    last = Some(p.clone());
                    return p;
                }
            }
        }
        // Відео скінчилося раніше (або його немає) — останній кадр чи звичайний фон.
        last.clone().unwrap_or_else(|| still.clone())
    };
    let result = (|| -> Result<(), String> {
        let stdin = enc.stdin.as_mut().ok_or("FFmpeg has no input")?;
        let mut first: Vec<tiny_skia::Pixmap> = Vec::with_capacity(fade);
        for _ in 0..fade {
            first.push(next_src(&mut dec));
        }
        let mut pos = 0usize;
        let mut write = |base: &tiny_skia::Pixmap, pos: &mut usize| -> Result<(), String> {
            ctx.check()?;
            let tt = *pos as f32 / n as f32;
            let frame = dvdino_menu::compose_frame(base, &overlay, bg, &m, tt, *pos as u64);
            stdin.write_all(frame.data()).map_err(|e| format!("FFmpeg stopped taking menu frames ({e})"))?;
            *pos += 1;
            on_frame(*pos as f64 / n as f64);
            Ok(())
        };
        for _ in fade..n {
            let base = if video.is_some() { next_src(&mut dec) } else { still.clone() };
            write(&base, &mut pos)?;
        }
        for (j, early) in first.iter().enumerate() {
            let late = next_src(&mut dec);
            let k = (j as f32 + 0.5) / fade as f32;
            let mut mix = late.clone();
            for (o, e) in mix.data_mut().iter_mut().zip(early.data()) {
                *o = (f32::from(*o) * (1.0 - k) + f32::from(*e) * k).round() as u8;
            }
            write(&mix, &mut pos)?;
        }
        Ok(())
    })();
    if let Some(mut d) = dec {
        let _ = d.kill();
        let _ = d.wait();
    }
    drop(enc.stdin.take());
    if result.is_err() {
        let _ = enc.kill();
    }
    let status = enc.wait().map_err(|e| e.to_string())?;
    if let Some(t) = err_thread {
        let _ = t.join();
    }
    result?;
    if !status.success() {
        let t = tail.lock().unwrap();
        for l in t.iter() {
            ctx.log(l.clone());
        }
        return Err(format!("Couldn't make the moving menu ({})", t.last().cloned().unwrap_or_default()));
    }
    Ok(())
}

/// Як `run_lines`, але stdin і stdout програми — файли; у журнал іде лише stderr.
fn run_redirect(ctx: &Ctx, mut cmd: std::process::Command, input: std::fs::File, output: std::fs::File) -> Result<(), String> {
    let mut child = cmd
        .stdin(Stdio::from(input))
        .stdout(Stdio::from(output))
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't start the program: {e}"))?;
    let mut last = String::new();
    if let Some(err) = child.stderr.take() {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            let line = line.trim_end().to_string();
            if !line.is_empty() {
                ctx.log(line.clone());
                last = line;
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    ctx.check()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("exit code {:?}: {last}", status.code()))
    }
}

fn author(ctx: &Ctx, work: &Path, req: &BuildRequest, files: &[String], menu: Option<&(Vec<dvdino_menu::Page>, Vec<String>)>) -> Result<PathBuf, String> {
    let dvdauthor = tools::resolve(ctx.dir.as_deref(), "dvdauthor").ok_or("dvdauthor not found")?;
    ctx.log("— Building the DVD structure (VIDEO_TS)");
    ctx.progress(Step::Author, 0.0, 0, "");
    let titles: Vec<AuthorTitle> = req
        .videos
        .iter()
        .zip(files)
        .map(|(v, f)| AuthorTitle { file: f.clone(), marks: v.marks() })
        .collect();
    // Лише відносні імена латиницею: dvdauthor на Windows не любить кирилицю в шляхах.
    let xml = match (menu, &req.menu) {
        (Some((pages, vobs)), Some(m)) => {
            let refs: Vec<dvdino_menu::TitleRef> =
                titles.iter().map(|t| dvdino_menu::TitleRef { file: t.file.clone(), chapters: dvd::chapters_csv(&t.marks) }).collect();
            dvdino_menu::dvdauthor_xml("dvd", req.standard.dvdauthor_format(), vobs, &refs, pages, m.doc.after)
        }
        _ => dvd::dvdauthor_xml("dvd", req.standard, &titles),
    };
    std::fs::write(work.join("dvd.xml"), xml).map_err(|e| format!("Couldn't write dvd.xml: {e}"))?;
    let mut cmd = tools::command(&dvdauthor);
    cmd.current_dir(work).args(["-x", "dvd.xml"]);
    cmd.env("VIDEO_FORMAT", if req.standard == Standard::Pal { "PAL" } else { "NTSC" });
    run_lines(ctx, cmd, |l| ctx.log(l.to_string())).map_err(|e| format!("dvdauthor couldn't build the disc ({e})"))?;
    let out = work.join("dvd");
    if !out.join("VIDEO_TS").join("VIDEO_TS.IFO").is_file() {
        return Err("dvdauthor finished, but VIDEO_TS wasn't created".into());
    }
    // Проміжні файли більше не потрібні — звільняємо місце.
    for f in files.iter().chain(menu.into_iter().flat_map(|m| m.1.iter())) {
        let _ = std::fs::remove_file(work.join(f));
    }
    ctx.progress(Step::Author, 100.0, 0, "");
    Ok(out)
}

fn make_iso(ctx: &Ctx, dvd_dir: &Path, out: &Path, req: &BuildRequest) -> Result<(), String> {
    ctx.log(format!("— ISO image: {}", out.display()));
    ctx.progress(Step::Iso, 0.0, 0, "");
    let label = dvdino_imapi::volume_label(&req.name);
    if cfg!(windows) {
        let mut last = Instant::now();
        dvdino_imapi::make_iso(dvd_dir, out, &label, req.disc == DiscType::Dvd9, &ctx.cancel, &mut |done, total| {
            if last.elapsed().as_millis() >= 300 || done == total {
                last = Instant::now();
                let pct = if total > 0 { done as f64 / total as f64 * 100.0 } else { 0.0 };
                ctx.progress(Step::Iso, pct, 0, "");
            }
        })
        .map_err(|e| if ctx.cancelled() { CANCELLED.to_string() } else { format!("ISO: {e}") })?;
    } else {
        let gi = tools::resolve(ctx.dir.as_deref(), "genisoimage").ok_or("genisoimage not found")?;
        let mut cmd = tools::command(&gi);
        cmd.args(["-dvd-video", "-quiet", "-V", &label, "-o"]).arg(out).arg(dvd_dir);
        run_lines(ctx, cmd, |l| ctx.log(l.to_string())).map_err(|e| format!("genisoimage ({e})"))?;
    }
    ctx.progress(Step::Iso, 100.0, 0, "");
    Ok(())
}

fn burn(ctx: &Ctx, dvd_dir: &Path, drive_id: &str, verify: bool, req: &BuildRequest) -> Result<(), String> {
    ctx.log("— Burning the disc");
    ctx.progress(Step::Burn, 0.0, 0, "");
    if !cfg!(windows) {
        return Err("Burning discs on Linux comes in version 2. Save an ISO image instead.".into());
    }
    let opts = dvdino_imapi::BurnOptions { volume: dvdino_imapi::volume_label(&req.name), verify, eject: true };
    // Звіт з потоку IMAPI2: ці дані потрібні всередині колбека, тож клонуємо.
    let report = ctx.report.clone();
    let steps = ctx.steps.clone();
    let started = ctx.started;
    let disc = ctx.disc;
    let items = ctx.items;
    let cb: dvdino_imapi::BurnCallback = Arc::new(move |p: dvdino_imapi::BurnProgress| {
        let c = Ctx { dir: None, cancel: Arc::new(AtomicBool::new(false)), report: report.clone(), steps: steps.clone(), disc, started, items };
        let pct = if p.total > 0 { p.done as f64 / p.total as f64 * 100.0 } else { 0.0 };
        match p.stage {
            dvdino_imapi::BurnStage::Preparing => c.progress(Step::Burn, 0.0, 0, "Preparing the disc"),
            dvdino_imapi::BurnStage::Writing => c.progress(Step::Burn, pct * 0.97, 0, ""),
            dvdino_imapi::BurnStage::Finishing => c.progress(Step::Burn, 99.0, 0, "Closing the disc"),
            dvdino_imapi::BurnStage::Verifying => {
                if steps.contains(&Step::Verify) {
                    c.progress(Step::Verify, 50.0, 0, "")
                }
            }
        }
    });
    dvdino_imapi::burn(dvd_dir, drive_id, &opts, ctx.cancel.clone(), cb)
        .map_err(|e| if ctx.cancelled() { CANCELLED.to_string() } else { e })?;
    ctx.progress(Step::Burn, 100.0, 0, "");
    if verify {
        ctx.progress(Step::Verify, 100.0, 0, "");
    }
    Ok(())
}

fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Інший диск — копіюємо.
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let dst = to.join(e.file_name());
        if e.file_type().map_err(|e| e.to_string())?.is_dir() {
            move_dir(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), &dst).map_err(|er| format!("{}: {er}", dst.display()))?;
        }
    }
    Ok(())
}

fn problem_text(p: &dvdino_menu::Problem) -> String {
    use dvdino_menu::ProblemKind::*;
    let what = match p.kind {
        NoAction => format!("the button “{}” does nothing", p.label),
        Overlap => format!("buttons overlap ({})", p.label),
        NoButtons => "there are no buttons".to_string(),
        TooManyButtons => format!("too many buttons ({})", p.label),
        OutsideSafe => format!("“{}” is outside the safe zone", p.label),
        MissingFont => format!("the font for “{}” wasn't found", p.label),
    };
    format!("{what} in “{}”", p.page_name)
}

/// Перевірки до старту, щоб не перекодовувати годину і лише тоді дізнатися про проблему.
pub fn validate(req: &BuildRequest) -> Result<dvd::Plan, String> {
    if req.videos.is_empty() {
        return Err("Add at least one video".into());
    }
    for v in &req.videos {
        if !Path::new(&v.path).is_file() {
            return Err(format!("File not found: {}", v.path));
        }
    }
    if let Some(m) = &req.menu {
        let doc = disc_doc(req, m)?;
        let pages = dvdino_menu::expand(&doc)?;
        if let Some(p) = dvdino_menu::check(&pages).into_iter().find(|p| p.blocks) {
            return Err(format!("The menu isn't ready: {}. Open the Menu editor and check it", problem_text(&p)));
        }
        for p in &pages {
            for pic in p.needs().0 {
                if !Path::new(&pic).is_file() {
                    return Err(format!("The menu picture wasn't found: {pic}"));
                }
            }
            if let Some(v) = p.bg.video_path() {
                if !Path::new(v).is_file() {
                    return Err(format!("The menu background video wasn't found: {v}"));
                }
            }
        }
    }
    let durations: Vec<f64> = req.videos.iter().map(|v| v.duration).collect();
    let menu_seconds = match &req.menu {
        Some(m) => dvdino_menu::expand(&disc_doc(req, m)?)?.iter().filter(|p| p.bg.moving()).map(|p| f64::from(p.bg.loop_len())).sum(),
        None => 0.0,
    };
    let plan = dvd::plan_with_menus(&durations, req.disc, req.quality, menu_seconds);
    if !plan.fits {
        return Err("The videos don't fit on the disc. Choose DVD-9 or Compact quality, or remove some videos".into());
    }
    match &req.output {
        Output::Folder { path } => {
            let p = Path::new(path);
            if p.join("VIDEO_TS").exists() {
                return Err("The chosen folder already has VIDEO_TS. Choose an empty folder".into());
            }
        }
        Output::Iso { path } | Output::Disc { also_iso: Some(path), .. } => {
            if path.trim().is_empty() {
                return Err("Choose where to save the ISO image".into());
            }
        }
        Output::Disc { .. } => {}
    }
    Ok(plan)
}

pub fn run(dir: Option<PathBuf>, req: BuildRequest, cancel: Arc<AtomicBool>, report: Reporter) -> Done {
    let disc = matches!(req.output, Output::Disc { .. });
    let ctx = Ctx {
        dir,
        cancel,
        report,
        steps: steps_for(&req.output, req.menu.is_some()),
        disc,
        started: Instant::now(),
        items: req.videos.len(),
    };
    let r = run_inner(&ctx, &req);
    let cancelled = ctx.cancelled() || r.as_ref().err().is_some_and(|e| e == CANCELLED);
    match r {
        Ok(output) => {
            ctx.log("— Done");
            Done { ok: true, cancelled: false, error: None, output }
        }
        Err(e) => {
            if cancelled {
                ctx.log("— Cancelled");
            } else {
                ctx.log(format!("ERROR: {e}"));
            }
            Done { ok: false, cancelled, error: (!cancelled).then_some(e), output: None }
        }
    }
}

fn run_inner(ctx: &Ctx, req: &BuildRequest) -> Result<Option<String>, String> {
    let plan = validate(req)?;
    ctx.log(format!(
        "DVDino: {} video(s), {} · {:?}, video {} kbit/s, ≈ {:.2} GB",
        req.videos.len(),
        if req.disc == DiscType::Dvd5 { "DVD-5" } else { "DVD-9" },
        req.standard,
        plan.video_kbps,
        plan.total_bytes as f64 / (1u64 << 30) as f64
    ));

    let base = std::env::temp_dir().join("DVDino");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let work = WorkDir(base.join(format!("job-{stamp}")));
    std::fs::create_dir_all(&work.0).map_err(|e| format!("Couldn't create the temporary folder: {e}"))?;

    if let Some(free) = dvdino_imapi::free_space(&work.0) {
        // Перекодовані файли + VIDEO_TS одночасно, плюс запас.
        let need = plan.total_bytes * 2 + 512 * 1024 * 1024;
        if free < need {
            return Err(format!(
                "Not enough space on the drive with temporary files ({}): needs ≈ {:.1} GB, free {:.1} GB",
                work.0.display(),
                need as f64 / (1u64 << 30) as f64,
                free as f64 / (1u64 << 30) as f64
            ));
        }
    }

    let files = encode(ctx, &work.0, req, plan.video_kbps)?;
    ctx.check()?;
    // Кодер міг трохи перевищити розрахунок — перевіряємо до запису, а не наприкінці.
    let actual: u64 = files.iter().filter_map(|f| std::fs::metadata(work.0.join(f)).ok()).map(|m| m.len()).sum();
    let cap = req.disc.capacity_bytes();
    if actual + actual / 100 > cap {
        return Err(format!(
            "After converting, the videos take {:.2} GB — more than {} holds. Choose Compact quality or DVD-9",
            actual as f64 / (1u64 << 30) as f64,
            if req.disc == DiscType::Dvd5 { "DVD-5" } else { "DVD-9" }
        ));
    }
    let menu = match &req.menu {
        Some(m) => Some(build_menu(ctx, &work.0, req, m)?),
        None => None,
    };
    ctx.check()?;
    let dvd_dir = author(ctx, &work.0, req, &files, menu.as_ref())?;
    ctx.check()?;

    match &req.output {
        Output::Folder { path } => {
            let target = Path::new(path);
            std::fs::create_dir_all(target).map_err(|e| format!("Couldn't create the folder: {e}"))?;
            for sub in ["VIDEO_TS", "AUDIO_TS"] {
                let from = dvd_dir.join(sub);
                if from.exists() {
                    move_dir(&from, &target.join(sub)).map_err(|e| format!("Couldn't save {sub}: {e}"))?;
                }
            }
            Ok(Some(target.join("VIDEO_TS").to_string_lossy().to_string()))
        }
        Output::Iso { path } => {
            make_iso(ctx, &dvd_dir, Path::new(path), req)?;
            Ok(Some(path.clone()))
        }
        Output::Disc { drive_id, verify, also_iso } => {
            if let Some(iso) = also_iso {
                make_iso(ctx, &dvd_dir, Path::new(iso), req)?;
                ctx.check()?;
            }
            burn(ctx, &dvd_dir, drive_id, *verify, req)?;
            Ok(also_iso.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Меню за замовчуванням — те саме, що створює інтерфейс (src/lib/menuDesign.ts).
    const SAMPLE: &str = include_str!("../menu/examples/sample.json");

    fn sample_for(videos: &[BuildVideo]) -> dvdino_menu::Doc {
        let mut d: dvdino_menu::Doc = serde_json::from_str(SAMPLE).unwrap();
        d.videos = videos
            .iter()
            .map(|v| dvdino_menu::VideoRef {
                label: v.name.clone(),
                path: v.path.clone(),
                duration: v.duration,
                chapters: v
                    .marks()
                    .into_iter()
                    .map(|at| dvdino_menu::Chapter { at, name: String::new(), thumb_at: None, picture: None })
                    .collect(),
                thumb_at: None,
                picture: None,
            })
            .collect();
        // Кнопки на кожне відео з прикладу: лишаємо стільки, скільки відео.
        let n = videos.len();
        d.screens[0].elements.retain(|e| !matches!(e.action, dvdino_menu::Action::Play { video } if video >= n));
        // Кнопка «Chapters» — лише коли є відео з главами (як у редакторі).
        if d.videos.iter().all(|v| v.chapters.len() < 2) {
            d.screens[0].elements.retain(|e| !matches!(e.action, dvdino_menu::Action::Chapters { .. }));
        }
        d
    }

    #[test]
    fn menu_blocks_build_when_a_button_does_nothing() {
        let v = BuildVideo { path: "a.mp4".into(), name: "a".into(), duration: 60.0, chapters: 1, has_audio: true, marks: None };
        let mut doc = sample_for(std::slice::from_ref(&v));
        let pages = dvdino_menu::expand(&doc).unwrap();
        assert!(dvdino_menu::check(&pages).iter().all(|p| !p.blocks), "{:?}", dvdino_menu::check(&pages));
        doc.screens[0].elements[2].action = dvdino_menu::Action::None;
        let req = BuildRequest {
            name: "x".into(),
            videos: vec![v],
            standard: Standard::Pal,
            disc: DiscType::Dvd5,
            quality: Quality::Auto,
            output: Output::Folder { path: "o".into() },
            menu: Some(MenuRequest { doc }),
        };
        let e = disc_doc(&req, req.menu.as_ref().unwrap()).and_then(|d| {
            let pages = dvdino_menu::expand(&d)?;
            dvdino_menu::check(&pages).into_iter().find(|p| p.blocks).map(|p| problem_text(&p)).ok_or_else(String::new)
        });
        assert!(e.unwrap().contains("does nothing"));
    }

    #[test]
    fn steps_depend_on_output() {
        assert_eq!(steps_for(&Output::Folder { path: "x".into() }, false), vec![Step::Encode, Step::Author]);
        assert_eq!(steps_for(&Output::Iso { path: "x".into() }, true), vec![Step::Encode, Step::Menu, Step::Author, Step::Iso]);
        assert_eq!(
            steps_for(&Output::Disc { drive_id: "d".into(), verify: true, also_iso: Some("a.iso".into()) }, false),
            vec![Step::Encode, Step::Author, Step::Iso, Step::Burn, Step::Verify]
        );
    }

    #[test]
    fn request_json_from_frontend() {
        let j = r#"{"name":"Літо","standard":"PAL","disc":"DVD-5","quality":"auto",
          "videos":[{"path":"a.mp4","name":"a.mp4","duration":60,"chapters":1,"hasAudio":true}],
          "output":{"kind":"disc","driveId":"X","verify":true,"alsoIso":null}}"#;
        let r: BuildRequest = serde_json::from_str(j).unwrap();
        assert!(matches!(r.output, Output::Disc { verify: true, .. }));
        assert!(r.menu.is_none());
        let j3 = format!(
            r#"{{"name":"x","standard":"PAL","disc":"DVD-5","quality":"auto",
              "videos":[{{"path":"a.mp4","name":"a.mp4","duration":600,"chapters":2,"hasAudio":true,"marks":[0,250.5]}}],
              "output":{{"kind":"folder","path":"o"}},"menu":{{"doc":{SAMPLE}}}}}"#
        );
        let r3: BuildRequest = serde_json::from_str(&j3).unwrap();
        assert_eq!(r3.videos[0].marks(), vec![0.0, 250.5]);
        let m = r3.menu.unwrap();
        assert_eq!(m.doc.after, dvdino_menu::After::Menu);
        assert!(m.doc.screens[0].elements.len() > 3);
        let j2 = r#"{"name":"x","standard":"NTSC","disc":"DVD-9","quality":"best","videos":[],"output":{"kind":"iso","path":"o.iso"}}"#;
        let r2: BuildRequest = serde_json::from_str(j2).unwrap();
        assert!(matches!(r2.output, Output::Iso { .. }));
        assert!(validate(&r2).is_err());
    }

    /// Повна збірка з двома короткими тестовими відео. Потребує ffmpeg і dvdauthor у PATH
    /// (у CI на Linux — встановлюються; якщо їх немає, тест пропускається).
    #[test]
    fn end_to_end_folder_and_iso() {
        let have = |t| tools::resolve(None, t).is_some();
        if !(have("ffmpeg") && have("dvdauthor")) {
            eprintln!("пропуск: немає ffmpeg/dvdauthor");
            return;
        }
        let tmp = std::env::temp_dir().join(format!("dvdino-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        // Широке відео зі звуком і вертикальне без звуку.
        let a = tmp.join("широке відео.mp4");
        let b = tmp.join("vertical.mp4");
        let ff = tools::resolve(None, "ffmpeg").unwrap();
        assert!(tools::command(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30", "-f", "lavfi", "-i", "sine=frequency=440", "-t", "4", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"])
            .arg(&a)
            .status()
            .unwrap()
            .success());
        assert!(tools::command(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=360x640:rate=25", "-t", "3", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&b)
            .status()
            .unwrap()
            .success());
        let vid = |p: &Path, dur: f64, audio: bool| BuildVideo {
            path: p.to_string_lossy().into(),
            name: p.file_name().unwrap().to_string_lossy().into(),
            duration: dur,
            chapters: 1,
            has_audio: audio,
            marks: None,
        };
        let logs = Arc::new(Mutex::new(Vec::new()));
        let last_pct = Arc::new(Mutex::new(0.0f64));
        let (l2, p2) = (logs.clone(), last_pct.clone());
        let report: Reporter = Arc::new(move |e| match e {
            Event::Log(s) => l2.lock().unwrap().push(s),
            Event::Progress(p) => *p2.lock().unwrap() = p.percent,
        });
        let out_dir = tmp.join("Мій DVD");
        let req = BuildRequest {
            name: "Test".into(),
            videos: vec![vid(&a, 4.0, true), vid(&b, 3.0, false)],
            standard: Standard::Pal,
            disc: DiscType::Dvd5,
            quality: Quality::Auto,
            output: Output::Folder { path: out_dir.to_string_lossy().into() },
            menu: None,
        };
        let done = run(None, req.clone(), Arc::new(AtomicBool::new(false)), report.clone());
        assert!(done.ok, "{:?}\n{}", done.error, logs.lock().unwrap().join("\n"));
        assert!(out_dir.join("VIDEO_TS/VIDEO_TS.IFO").is_file());
        assert!(out_dir.join("VIDEO_TS/VTS_01_1.VOB").is_file());
        assert!((*last_pct.lock().unwrap() - 100.0).abs() < 0.01);

        if have("genisoimage") && !cfg!(windows) {
            let iso = tmp.join("test.iso");
            let mut r2 = req.clone();
            r2.output = Output::Iso { path: iso.to_string_lossy().into() };
            let d2 = run(None, r2, Arc::new(AtomicBool::new(false)), report.clone());
            assert!(d2.ok, "{:?}", d2.error);
            assert!(std::fs::metadata(&iso).unwrap().len() > 100_000);
        }

        // Диск із меню (PAL і NTSC): spumux додає кнопки, dvdauthor робить меню VTS_01_0.
        // У CI spumux є завжди (пакет dvdauthor), тож там цю частину не можна пропустити.
        assert!(have("spumux") || std::env::var_os("CI").is_none(), "spumux is missing in CI");
        if have("spumux") {
            for std in [Standard::Pal, Standard::Ntsc] {
                let mut rm = req.clone();
                let dir = tmp.join(format!("menu-{std:?}"));
                rm.standard = std;
                rm.output = Output::Folder { path: dir.to_string_lossy().into() };
                // Перше відео (4 с) ділимо на дві глави — буде меню глав із кадрами.
                // Позначка має стояти щонайменше за 2 с до кінця, інакше її відкине clean_marks.
                rm.videos[0].marks = Some(vec![0.0, 1.5]);
                let mut doc = sample_for(&rm.videos);
                // Етап 5: рухомі меню. PAL — своє відео зі звуком під головним меню і сніг
                // у меню глав; NTSC — наближення готового фону.
                if std == Standard::Pal {
                    let bg = &mut doc.screens[0].bg;
                    bg.video = Some(a.to_string_lossy().into());
                    bg.video_start = 0.5;
                    bg.loop_secs = 5;
                    bg.sound = true;
                    doc.chapters.bg.anim = dvdino_menu::Anim::Snow;
                    doc.chapters.bg.loop_secs = 5;
                } else {
                    doc.screens[0].bg.anim = dvdino_menu::Anim::Zoom;
                    doc.screens[0].bg.preset = dvdino_menu::Preset::Aurora;
                    doc.screens[0].bg.loop_secs = 5;
                }
                rm.menu = Some(MenuRequest { doc });
                let dm = run(None, rm, Arc::new(AtomicBool::new(false)), report.clone());
                assert!(dm.ok, "{:?}\n{}", dm.error, logs.lock().unwrap().join("\n"));
                assert!(dir.join("VIDEO_TS/VTS_01_0.VOB").is_file(), "menu VOB is missing");
                assert!(dir.join("VIDEO_TS/VTS_01_0.IFO").is_file());
                let log = logs.lock().unwrap().join("\n");
                assert!(log.contains("menu 2 of 2"), "no chapter menu page in the log");
                assert!(log.contains("moving menu"), "the moving menu wasn't built");
            }
        } else {
            eprintln!("пропуск меню: немає spumux");
        }

        // Скасування до початку: нічого не створюється.
        let mut r3 = req;
        let cancelled_dir = tmp.join("cancelled");
        r3.output = Output::Folder { path: cancelled_dir.to_string_lossy().into() };
        let d3 = run(None, r3, Arc::new(AtomicBool::new(true)), report);
        assert!(!d3.ok && d3.cancelled);
        assert!(!cancelled_dir.join("VIDEO_TS").exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Ручна перевірка розробником: збирає ISO з власних файлів і залишає результат.
    /// `DVDINO_E2E_INPUTS="a.mp4;b.mov" DVDINO_E2E_OUT=out.iso cargo test manual_iso -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn manual_iso() {
        let inputs = std::env::var("DVDINO_E2E_INPUTS").expect("DVDINO_E2E_INPUTS");
        let out = std::env::var("DVDINO_E2E_OUT").expect("DVDINO_E2E_OUT");
        let videos = inputs
            .split(';')
            .map(|p| {
                let i = crate::media::probe(None, p).unwrap();
                BuildVideo {
                    path: p.into(),
                    name: i.name,
                    duration: i.duration,
                    chapters: dvd::default_chapters(i.duration),
                    has_audio: i.has_audio,
                    marks: None,
                }
            })
            .collect();
        let report: Reporter = Arc::new(|e| {
            if let Event::Log(l) = e {
                println!("{l}")
            }
        });
        let output = if out.ends_with(".iso") { Output::Iso { path: out } } else { Output::Folder { path: out } };
        let req =
            BuildRequest { name: "Manual".into(), videos, standard: Standard::Pal, disc: DiscType::Dvd5, quality: Quality::Auto, output, menu: None };
        let d = run(None, req, Arc::new(AtomicBool::new(false)), report);
        assert!(d.ok, "{:?}", d.error);
    }
}
