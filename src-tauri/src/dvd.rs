//! Розрахунки для диска без меню: місце, бітрейт, глави, команди FFmpeg і XML для dvdauthor.
//! Тут немає запуску програм — лише чисті функції, тож усе легко перевірити тестами.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standard {
    #[serde(rename = "PAL")]
    Pal,
    #[serde(rename = "NTSC")]
    Ntsc,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscType {
    #[serde(rename = "DVD-5")]
    Dvd5,
    #[serde(rename = "DVD-9")]
    Dvd9,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// «Найвища» — 8 Мбіт/с.
    Best,
    /// «Авто» — найвищий бітрейт, з яким усе вміщається (2–9 Мбіт/с).
    Auto,
    /// «Компактна» — 4 Мбіт/с.
    Compact,
}

pub const SECTOR: u64 = 2048;
/// Звук: AC-3 стерео 48 кГц.
pub const AUDIO_KBPS: u32 = 192;
pub const MIN_VIDEO_KBPS: u32 = 2000;
pub const MAX_VIDEO_KBPS: u32 = 9000;
/// Пікова швидкість відео. Разом зі звуком — у межах 10,08 Мбіт/с стандарту DVD.
pub const PEAK_VIDEO_KBPS: u32 = 9300;
/// Скільки додають контейнер MPEG-PS і навігація DVD (з невеликим запасом).
const MUX_OVERHEAD: f64 = 1.035;
/// Інтервал глав за замовчуванням — 5 хвилин.
pub const CHAPTER_STEP_S: f64 = 300.0;

impl DiscType {
    /// Скільки байтів реально вміщує болванка.
    /// DVD-5: 2 295 104 сектори (DVD±R). DVD-9: 4 148 992 (DVD-R DL — менший із двох типів).
    pub fn capacity_bytes(self) -> u64 {
        match self {
            DiscType::Dvd5 => 2_295_104 * SECTOR,
            DiscType::Dvd9 => 4_148_992 * SECTOR,
        }
    }
}

impl Standard {
    pub fn height(self) -> u32 {
        match self {
            Standard::Pal => 576,
            Standard::Ntsc => 480,
        }
    }
    fn ffmpeg_target(self) -> &'static str {
        match self {
            Standard::Pal => "pal-dvd",
            Standard::Ntsc => "ntsc-dvd",
        }
    }
    pub fn dvdauthor_format(self) -> &'static str {
        match self {
            Standard::Pal => "pal",
            Standard::Ntsc => "ntsc",
        }
    }
}

/// Скільки байтів займе відео тривалістю `seconds` з бітрейтом `video_kbps`.
pub fn estimate_bytes(seconds: f64, video_kbps: u32) -> u64 {
    let bits = seconds.max(0.0) * f64::from(video_kbps + AUDIO_KBPS) * 1000.0;
    (bits / 8.0 * MUX_OVERHEAD).ceil() as u64
}

/// Бітрейт відео для «Авто»: найвищий, з яким усе вміщається, у межах 2–9 Мбіт/с.
pub fn auto_kbps(total_seconds: f64, disc: DiscType) -> u32 {
    if total_seconds <= 0.0 {
        return MAX_VIDEO_KBPS;
    }
    // 3,5 % запасу (кодер іноді трохи перевищує середній бітрейт) + місце на службові файли.
    let usable = disc.capacity_bytes() as f64 * 0.965 - 4.0 * 1024.0 * 1024.0;
    let total_kbps = usable * 8.0 / MUX_OVERHEAD / total_seconds / 1000.0;
    let video = total_kbps - f64::from(AUDIO_KBPS);
    (video.floor().max(0.0) as u32).clamp(MIN_VIDEO_KBPS, MAX_VIDEO_KBPS)
}

pub fn video_kbps(q: Quality, total_seconds: f64, disc: DiscType) -> u32 {
    match q {
        Quality::Best => 8000,
        Quality::Compact => 4000,
        Quality::Auto => auto_kbps(total_seconds, disc),
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub video_kbps: u32,
    pub total_seconds: f64,
    pub total_bytes: u64,
    pub capacity_bytes: u64,
    pub fits: bool,
    /// Розмір кожного відео, у тому ж порядку.
    pub sizes: Vec<u64>,
}

pub fn plan(durations: &[f64], disc: DiscType, q: Quality) -> Plan {
    let total_seconds: f64 = durations.iter().sum();
    let kbps = video_kbps(q, total_seconds, disc);
    let sizes: Vec<u64> = durations.iter().map(|d| estimate_bytes(*d, kbps)).collect();
    let total_bytes = sizes.iter().sum::<u64>() + 1024 * 1024;
    let capacity_bytes = disc.capacity_bytes();
    Plan { video_kbps: kbps, total_seconds, total_bytes, capacity_bytes, fits: total_bytes <= capacity_bytes, sizes }
}

/// Кількість глав за замовчуванням: на початку і далі кожні 5 хвилин.
pub fn default_chapters(seconds: f64) -> u32 {
    if seconds <= 1.0 {
        return 1;
    }
    (((seconds - 1.0) / CHAPTER_STEP_S).floor() as u32 + 1).min(99)
}

/// Моменти початку глав у секундах. Якщо кількість — як за замовчуванням, глави рівно
/// кожні 5 хвилин; інакше — рівномірно по всьому відео.
pub fn chapter_marks(seconds: f64, count: u32) -> Vec<f64> {
    let n = count.clamp(1, 99);
    let step = if n == default_chapters(seconds) { CHAPTER_STEP_S } else { seconds / f64::from(n) };
    (0..n)
        .map(|i| (f64::from(i) * step).floor())
        // Остання глава не може починатися в самому кінці відео.
        .filter(|t| *t == 0.0 || *t < seconds - 2.0)
        .collect()
}

/// Свої початки глав, приведені до ладу: перша — на 0, по зростанню, щонайменше 1 с одна
/// від одної, не ближче 2 с до кінця відео, не більше 99 (межа DVD).
pub fn clean_marks(marks: &[f64], seconds: f64) -> Vec<f64> {
    let mut v: Vec<f64> = marks.iter().copied().filter(|t| t.is_finite() && *t > 0.0 && *t < seconds - 2.0).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let mut out = vec![0.0];
    for t in v {
        if t - out[out.len() - 1] >= 1.0 && out.len() < 99 {
            out.push((t * 10.0).round() / 10.0);
        }
    }
    out
}

fn hms(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Аргументи FFmpeg для перекодування одного відео в MPEG-2 + AC-3 для DVD.
/// Кадр завжди 4:3; широке відео отримує чорні смуги зверху і знизу, нічого не обрізається.
pub fn ffmpeg_args(input: &str, output: &str, std: Standard, kbps: u32, has_audio: bool) -> Vec<String> {
    let h = std.height();
    // 1) квадратні пікселі; 2) вписати в кадр 4:3 з квадратними пікселями; 3) смуги;
    // 4) стиснути до 720 пікселів у ширину, як вимагає DVD.
    let sq_w = h * 4 / 3;
    let vf = format!(
        "scale=trunc(iw*sar/2)*2:ih,scale={sq_w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,\
pad={sq_w}:{h}:(ow-iw)/2:(oh-ih)/2:black,scale=720:{h},setsar=1,setdar=4/3"
    );
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-y", "-i", input].iter().map(|s| s.to_string()).collect();
    if !has_audio {
        a.extend(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"].map(String::from));
    }
    a.extend(["-map", "0:v:0", "-map"].map(String::from));
    a.push(if has_audio { "0:a:0".into() } else { "1:a:0".into() });
    if !has_audio {
        a.push("-shortest".into());
    }
    a.extend([
        "-vf".to_string(),
        vf,
        "-target".into(),
        std.ffmpeg_target().into(),
        "-aspect".into(),
        "4:3".into(),
        "-b:v".into(),
        format!("{kbps}k"),
        "-maxrate".into(),
        format!("{PEAK_VIDEO_KBPS}k"),
        "-bufsize".into(),
        "1835k".into(),
        "-c:a".into(),
        "ac3".into(),
        "-b:a".into(),
        format!("{AUDIO_KBPS}k"),
        "-ar".into(),
        "48000".into(),
        "-ac".into(),
        "2".into(),
        "-sn".into(),
        "-dn".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        output.into(),
    ]);
    a
}

/// Початки глав для dvdauthor: "0:00:00,0:05:00".
pub fn chapters_csv(marks: &[f64]) -> String {
    marks.iter().map(|m| hms(*m)).collect::<Vec<_>>().join(",")
}

/// Аргументи FFmpeg для меню: нерухомий кадр із PNG на 2 секунди з тишею (dvdauthor тримає його на екрані).
pub fn menu_ffmpeg_args(png: &str, output: &str, std: Standard) -> Vec<String> {
    let rate = if std == Standard::Pal { "25" } else { "30000/1001" };
    let h = std.height();
    [
        "-hide_banner", "-nostdin", "-y", "-loop", "1", "-framerate", rate, "-i", png,
        "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-map", "0:v:0", "-map", "1:a:0", "-t", "2",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([
        "-vf".to_string(),
        format!("scale=720:{h},setsar=1,setdar=4/3"),
        "-target".into(),
        std.ffmpeg_target().into(),
        "-aspect".into(),
        "4:3".into(),
        "-b:v".into(),
        "5000k".into(),
        "-c:a".into(),
        "ac3".into(),
        "-b:a".into(),
        format!("{AUDIO_KBPS}k"),
        "-ar".into(),
        "48000".into(),
        "-ac".into(),
        "2".into(),
        output.into(),
    ])
    .collect()
}

/// Одне відео для dvdauthor: файл MPEG і моменти глав.
pub struct AuthorTitle {
    pub file: String,
    pub marks: Vec<f64>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// XML для dvdauthor: диск без меню. Відео грають одне за одним, після останнього плеєр зупиняється.
pub fn dvdauthor_xml(dest: &str, std: Standard, titles: &[AuthorTitle]) -> String {
    let fmt = std.dvdauthor_format();
    let mut x = String::new();
    x.push_str(&format!("<dvdauthor dest=\"{}\">\n", xml_escape(dest)));
    x.push_str("  <vmgm>\n    <fpc>jump title 1;</fpc>\n  </vmgm>\n");
    x.push_str("  <titleset>\n    <titles>\n");
    x.push_str(&format!("      <video format=\"{fmt}\" aspect=\"4:3\" />\n"));
    x.push_str("      <audio format=\"ac3\" />\n");
    for (i, t) in titles.iter().enumerate() {
        let chapters: Vec<String> = t.marks.iter().map(|m| hms(*m)).collect();
        let post = if i + 1 < titles.len() { format!("jump title {};", i + 2) } else { "exit;".to_string() };
        x.push_str(&format!(
            "      <pgc>\n        <vob file=\"{}\" chapters=\"{}\" />\n        <post>{post}</post>\n      </pgc>\n",
            xml_escape(&t.file),
            chapters.join(",")
        ));
    }
    x.push_str("    </titles>\n  </titleset>\n</dvdauthor>\n");
    x
}

/// Розбирає рядок прогресу FFmpeg (`-progress pipe:1`): поточна позиція в секундах.
pub fn parse_progress_line(line: &str) -> Option<f64> {
    let (k, v) = line.trim().split_once('=')?;
    match k {
        "out_time_us" | "out_time_ms" => v.trim().parse::<i64>().ok().filter(|x| *x >= 0).map(|us| us as f64 / 1e6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity() {
        assert_eq!(DiscType::Dvd5.capacity_bytes(), 4_700_372_992);
        assert!(DiscType::Dvd9.capacity_bytes() > 8_400_000_000);
    }

    #[test]
    fn auto_bitrate_fits_and_is_clamped() {
        // 1 година на DVD-5 — вміщується з високою якістю, але не більше 9 Мбіт/с.
        let k = auto_kbps(3600.0, DiscType::Dvd5);
        assert!((8000..=9000).contains(&k), "{k}");
        // 2 години — близько 4,8 Мбіт/с.
        let k = auto_kbps(7200.0, DiscType::Dvd5);
        assert!((4500..5000).contains(&k), "{k}");
        let p = plan(&[3600.0, 3600.0], DiscType::Dvd5, Quality::Auto);
        assert!(p.fits, "{p:?}");
        // 6 годин — навіть 2 Мбіт/с не врятують.
        assert_eq!(auto_kbps(6.0 * 3600.0, DiscType::Dvd5), MIN_VIDEO_KBPS);
        assert!(!plan(&[6.0 * 3600.0], DiscType::Dvd5, Quality::Auto).fits);
        // Коротке відео — 9 Мбіт/с.
        assert_eq!(auto_kbps(60.0, DiscType::Dvd5), MAX_VIDEO_KBPS);
    }

    #[test]
    fn fixed_qualities() {
        assert_eq!(video_kbps(Quality::Best, 10.0, DiscType::Dvd5), 8000);
        assert_eq!(video_kbps(Quality::Compact, 10.0, DiscType::Dvd9), 4000);
        // 2 години на «Найвищій» не вміщаються на DVD-5, а на DVD-9 — так.
        assert!(!plan(&[7200.0], DiscType::Dvd5, Quality::Best).fits);
        assert!(plan(&[7200.0], DiscType::Dvd9, Quality::Best).fits);
    }

    #[test]
    fn chapters_every_five_minutes() {
        assert_eq!(default_chapters(42.0 * 60.0 + 13.0), 9);
        assert_eq!(default_chapters(600.0), 2);
        assert_eq!(default_chapters(30.0), 1);
        let m = chapter_marks(42.0 * 60.0 + 13.0, 9);
        assert_eq!(m.len(), 9);
        assert_eq!(m[1], 300.0);
        assert_eq!(m[8], 2400.0);
        // Інша кількість — рівномірно.
        let m = chapter_marks(600.0, 4);
        assert_eq!(m, vec![0.0, 150.0, 300.0, 450.0]);
        assert_eq!(chapter_marks(5.0, 1), vec![0.0]);
    }

    #[test]
    fn own_chapter_marks_are_cleaned() {
        assert_eq!(clean_marks(&[300.0, 0.0, 120.0, 120.4, 599.0, -5.0], 600.0), vec![0.0, 120.0, 300.0]);
        assert_eq!(clean_marks(&[], 10.0), vec![0.0]);
        let many: Vec<f64> = (1..200).map(f64::from).collect();
        assert_eq!(clean_marks(&many, 1000.0).len(), 99);
    }

    #[test]
    fn xml_plays_titles_in_order() {
        let x = dvdauthor_xml(
            "out",
            Standard::Pal,
            &[AuthorTitle { file: "t01.mpg".into(), marks: vec![0.0, 300.0] }, AuthorTitle { file: "t02.mpg".into(), marks: vec![0.0] }],
        );
        assert!(x.contains("<fpc>jump title 1;</fpc>"));
        assert!(x.contains("chapters=\"0:00:00,0:05:00\""));
        assert!(x.contains("<post>jump title 2;</post>"));
        assert!(x.contains("<post>exit;</post>"));
        assert!(x.contains("format=\"pal\" aspect=\"4:3\""));
    }

    #[test]
    fn ffmpeg_letterbox_and_silence() {
        let a = ffmpeg_args("in.mp4", "out.mpg", Standard::Ntsc, 5000, false);
        let j = a.join(" ");
        assert!(j.contains("-target ntsc-dvd"));
        assert!(j.contains("scale=640:480:force_original_aspect_ratio=decrease"));
        assert!(j.contains("anullsrc"));
        assert!(j.contains("-map 1:a:0"));
        assert!(j.contains("-b:v 5000k"));
        assert_eq!(a.last().unwrap(), "out.mpg");
    }

    #[test]
    fn progress_lines() {
        assert_eq!(parse_progress_line("out_time_us=1500000"), Some(1.5));
        assert_eq!(parse_progress_line("out_time_us=N/A"), None);
        assert_eq!(parse_progress_line("progress=continue"), None);
    }
}
