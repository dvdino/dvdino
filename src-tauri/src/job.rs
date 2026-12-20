//! Збірка диска: перекодування → структура DVD → ISO / запис.
//! Працює у фоновому потоці й повідомляє про хід роботи через `Reporter`.

use crate::dvd::{self, AuthorTitle, DiscType, Quality, Standard};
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
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Encode,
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
        let remaining = (percent > 2.0 && elapsed > 10.0).then(|| elapsed * (100.0 - percent) / percent);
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

pub const CANCELLED: &str = "Скасовано";

/// Тимчасова папка збірки; видаляється, щойно збірка завершилася (і з помилкою теж).
struct WorkDir(PathBuf);
impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn steps_for(o: &Output) -> Vec<Step> {
    match o {
        Output::Folder { .. } => vec![Step::Encode, Step::Author],
        Output::Iso { .. } => vec![Step::Encode, Step::Author, Step::Iso],
        Output::Disc { verify, also_iso, .. } => {
            let mut v = vec![Step::Encode, Step::Author];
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
        .map_err(|e| format!("Не вдалося запустити програму: {e}"))?;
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
        Err(format!("код {:?}: {}", status.code(), last))
    }
}

fn encode(ctx: &Ctx, work: &Path, req: &BuildRequest, kbps: u32) -> Result<Vec<String>, String> {
    let ffmpeg = tools::resolve(ctx.dir.as_deref(), "ffmpeg").ok_or("FFmpeg не знайдено")?;
    let total: f64 = req.videos.iter().map(|v| v.duration).sum::<f64>().max(1.0);
    let mut before = 0.0;
    let mut files = Vec::new();
    for (i, v) in req.videos.iter().enumerate() {
        ctx.check()?;
        let file = format!("t{:02}.mpg", i + 1);
        let out = work.join(&file);
        ctx.log(format!("— Перекодування {} з {}: {}", i + 1, req.videos.len(), v.name));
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
        .map_err(|e| format!("Не вдалося перекодувати «{}» ({e})", v.name))?;
        before += v.duration;
        files.push(file);
    }
    ctx.progress(Step::Encode, 100.0, req.videos.len(), "");
    Ok(files)
}

fn author(ctx: &Ctx, work: &Path, req: &BuildRequest, files: &[String]) -> Result<PathBuf, String> {
    let dvdauthor = tools::resolve(ctx.dir.as_deref(), "dvdauthor").ok_or("dvdauthor не знайдено")?;
    ctx.log("— Створення структури DVD (VIDEO_TS)");
    ctx.progress(Step::Author, 0.0, 0, "");
    let titles: Vec<AuthorTitle> = req
        .videos
        .iter()
        .zip(files)
        .map(|(v, f)| AuthorTitle { file: f.clone(), marks: dvd::chapter_marks(v.duration, v.chapters) })
        .collect();
    // Лише відносні імена латиницею: dvdauthor на Windows не любить кирилицю в шляхах.
    std::fs::write(work.join("dvd.xml"), dvd::dvdauthor_xml("dvd", req.standard, &titles))
        .map_err(|e| format!("Не вдалося записати dvd.xml: {e}"))?;
    let mut cmd = tools::command(&dvdauthor);
    cmd.current_dir(work).args(["-x", "dvd.xml"]);
    cmd.env("VIDEO_FORMAT", if req.standard == Standard::Pal { "PAL" } else { "NTSC" });
    run_lines(ctx, cmd, |l| ctx.log(l.to_string())).map_err(|e| format!("dvdauthor не зміг скласти диск ({e})"))?;
    let out = work.join("dvd");
    if !out.join("VIDEO_TS").join("VIDEO_TS.IFO").is_file() {
        return Err("dvdauthor завершився, але VIDEO_TS не зʼявилася".into());
    }
    // Проміжні файли більше не потрібні — звільняємо місце.
    for f in files {
        let _ = std::fs::remove_file(work.join(f));
    }
    ctx.progress(Step::Author, 100.0, 0, "");
    Ok(out)
}

fn make_iso(ctx: &Ctx, dvd_dir: &Path, out: &Path, req: &BuildRequest) -> Result<(), String> {
    ctx.log(format!("— ISO-образ: {}", out.display()));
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
        let gi = tools::resolve(ctx.dir.as_deref(), "genisoimage").ok_or("genisoimage не знайдено")?;
        let mut cmd = tools::command(&gi);
        cmd.args(["-dvd-video", "-quiet", "-V", &label, "-o"]).arg(out).arg(dvd_dir);
        run_lines(ctx, cmd, |l| ctx.log(l.to_string())).map_err(|e| format!("genisoimage ({e})"))?;
    }
    ctx.progress(Step::Iso, 100.0, 0, "");
    Ok(())
}

fn burn(ctx: &Ctx, dvd_dir: &Path, drive_id: &str, verify: bool, req: &BuildRequest) -> Result<(), String> {
    ctx.log("— Запис диска");
    ctx.progress(Step::Burn, 0.0, 0, "");
    if !cfg!(windows) {
        return Err("Запис диска в Linux зʼявиться у версії 2. Збережіть ISO-образ.".into());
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
            dvdino_imapi::BurnStage::Preparing => c.progress(Step::Burn, 0.0, 0, "Підготовка диска"),
            dvdino_imapi::BurnStage::Writing => c.progress(Step::Burn, pct * 0.97, 0, ""),
            dvdino_imapi::BurnStage::Finishing => c.progress(Step::Burn, 99.0, 0, "Закриття диска"),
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

/// Перевірки до старту, щоб не перекодовувати годину і лише тоді дізнатися про проблему.
pub fn validate(req: &BuildRequest) -> Result<dvd::Plan, String> {
    if req.videos.is_empty() {
        return Err("Додайте хоча б одне відео".into());
    }
    for v in &req.videos {
        if !Path::new(&v.path).is_file() {
            return Err(format!("Файл не знайдено: {}", v.path));
        }
    }
    let durations: Vec<f64> = req.videos.iter().map(|v| v.duration).collect();
    let plan = dvd::plan(&durations, req.disc, req.quality);
    if !plan.fits {
        return Err("Відео не вміщуються на диск. Оберіть DVD-9 або компактну якість, чи приберіть частину відео".into());
    }
    match &req.output {
        Output::Folder { path } => {
            let p = Path::new(path);
            if p.join("VIDEO_TS").exists() {
                return Err("У вибраній папці вже є VIDEO_TS. Оберіть порожню папку".into());
            }
        }
        Output::Iso { path } | Output::Disc { also_iso: Some(path), .. } => {
            if path.trim().is_empty() {
                return Err("Вкажіть, куди зберегти ISO-образ".into());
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
        steps: steps_for(&req.output),
        disc,
        started: Instant::now(),
        items: req.videos.len(),
    };
    let r = run_inner(&ctx, &req);
    let cancelled = ctx.cancelled() || r.as_ref().err().is_some_and(|e| e == CANCELLED);
    match r {
        Ok(output) => {
            ctx.log("— Готово");
            Done { ok: true, cancelled: false, error: None, output }
        }
        Err(e) => {
            if cancelled {
                ctx.log("— Скасовано");
            } else {
                ctx.log(format!("ПОМИЛКА: {e}"));
            }
            Done { ok: false, cancelled, error: (!cancelled).then_some(e), output: None }
        }
    }
}

fn run_inner(ctx: &Ctx, req: &BuildRequest) -> Result<Option<String>, String> {
    let plan = validate(req)?;
    ctx.log(format!(
        "DVDino: {} відео, {} · {:?}, відео {} кбіт/с, ≈ {:.2} ГБ",
        req.videos.len(),
        if req.disc == DiscType::Dvd5 { "DVD-5" } else { "DVD-9" },
        req.standard,
        plan.video_kbps,
        plan.total_bytes as f64 / (1u64 << 30) as f64
    ));

    let base = std::env::temp_dir().join("DVDino");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let work = WorkDir(base.join(format!("job-{stamp}")));
    std::fs::create_dir_all(&work.0).map_err(|e| format!("Не вдалося створити тимчасову папку: {e}"))?;

    if let Some(free) = dvdino_imapi::free_space(&work.0) {
        // Перекодовані файли + VIDEO_TS одночасно, плюс запас.
        let need = plan.total_bytes * 2 + 512 * 1024 * 1024;
        if free < need {
            return Err(format!(
                "Замало місця на диску з тимчасовими файлами ({}): потрібно ≈ {:.1} ГБ, вільно {:.1} ГБ",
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
            "Після перекодування відео займають {:.2} ГБ — це більше, ніж вміщує {}. Оберіть «Компактну» якість або DVD-9",
            actual as f64 / (1u64 << 30) as f64,
            if req.disc == DiscType::Dvd5 { "DVD-5" } else { "DVD-9" }
        ));
    }
    let dvd_dir = author(ctx, &work.0, req, &files)?;
    ctx.check()?;

    match &req.output {
        Output::Folder { path } => {
            let target = Path::new(path);
            std::fs::create_dir_all(target).map_err(|e| format!("Не вдалося створити папку: {e}"))?;
            for sub in ["VIDEO_TS", "AUDIO_TS"] {
                let from = dvd_dir.join(sub);
                if from.exists() {
                    move_dir(&from, &target.join(sub)).map_err(|e| format!("Не вдалося зберегти {sub}: {e}"))?;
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

    #[test]
    fn steps_depend_on_output() {
        assert_eq!(steps_for(&Output::Folder { path: "x".into() }), vec![Step::Encode, Step::Author]);
        assert_eq!(
            steps_for(&Output::Disc { drive_id: "d".into(), verify: true, also_iso: Some("a.iso".into()) }),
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
                BuildVideo { path: p.into(), name: i.name, duration: i.duration, chapters: dvd::default_chapters(i.duration), has_audio: i.has_audio }
            })
            .collect();
        let report: Reporter = Arc::new(|e| {
            if let Event::Log(l) = e {
                println!("{l}")
            }
        });
        let output = if out.ends_with(".iso") { Output::Iso { path: out } } else { Output::Folder { path: out } };
        let req = BuildRequest { name: "Manual".into(), videos, standard: Standard::Pal, disc: DiscType::Dvd5, quality: Quality::Auto, output };
        let d = run(None, req, Arc::new(AtomicBool::new(false)), report);
        assert!(d.ok, "{:?}", d.error);
    }
}
