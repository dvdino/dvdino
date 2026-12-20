//! DVDino: ISO-образ і запис диска засобами самої Windows.
//!
//! * ISO — через IMAPI2FS (файлова система ISO 9660 + UDF 1.02, як вимагає DVD-Video).
//! * Запис — через IMAPI2 (служба запису дисків, яка є в кожній Windows).
//!
//! Нічого встановлювати не треба. На інших системах функції повертають помилку:
//! там DVDino користується genisoimage / growisofs (Linux — версія 2).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Привід для запису дисків.
#[derive(Debug, Clone)]
pub struct Drive {
    /// Внутрішній ідентифікатор IMAPI2 — його передаємо в [`burn`].
    pub id: String,
    /// Буква диска, наприклад `E:`.
    pub letter: String,
    /// Назва приводу від виробника.
    pub name: String,
    /// Що вставлено в привід.
    pub media: Media,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Media {
    /// Диска немає або привід не може його прочитати.
    None,
    /// Вставлено диск, на який DVDino не пише (CD, BD, DVD-ROM…).
    Unsupported { kind: String },
    /// Записуваний DVD.
    Dvd {
        /// DVD+R, DVD-RW тощо.
        kind: String,
        dual_layer: bool,
        rewritable: bool,
        blank: bool,
        free_bytes: u64,
    },
}

/// Що зараз робить запис.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurnStage {
    /// Перевірка диска, калібрування лазера, підготовка.
    Preparing,
    Writing,
    /// Закриття сесії диска.
    Finishing,
    /// Перевірка записаного.
    Verifying,
}

#[derive(Debug, Clone, Copy)]
pub struct BurnProgress {
    pub stage: BurnStage,
    /// Записано секторів / усього (по 2048 байт).
    pub done: u64,
    pub total: u64,
}

pub type BurnCallback = Arc<dyn Fn(BurnProgress) + Send + Sync>;

/// Назва тому для диска: лише A–Z, 0–9 і `_`, до 32 знаків.
pub fn volume_label(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| c.to_ascii_uppercase())
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let mut out = String::new();
    for c in s.chars() {
        if c == '_' && (out.is_empty() || out.ends_with('_')) {
            continue;
        }
        out.push(c);
    }
    let out: String = out.trim_end_matches('_').chars().take(32).collect();
    let out = out.trim_end_matches('_').to_string();
    if out.is_empty() {
        "DVDINO".to_string()
    } else {
        out
    }
}

#[cfg(windows)]
mod win;

/// Робить ISO-образ DVD-Video з папки, у якій лежить `VIDEO_TS` (і `AUDIO_TS`).
/// `on_progress(записано_байт, усього_байт)`.
pub fn make_iso(
    src: &Path,
    out: &Path,
    volume: &str,
    dual_layer: bool,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::make_iso(src, out, volume, dual_layer, cancel, on_progress)
    }
    #[cfg(not(windows))]
    {
        let _ = (src, out, volume, dual_layer, cancel, on_progress);
        Err("ISO via IMAPI2FS is available only on Windows".into())
    }
}

/// Список приводів, які вміють записувати.
pub fn list_drives() -> Result<Vec<Drive>, String> {
    #[cfg(windows)]
    {
        win::list_drives()
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

/// Скільки байтів вільно на диску, де лежить `path` (лише Windows; інакше `None`).
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        win::free_space(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Налаштування запису.
#[derive(Debug, Clone)]
pub struct BurnOptions {
    pub volume: String,
    /// Перевірити записане (швидка перевірка IMAPI2).
    pub verify: bool,
    /// Висунути диск після запису.
    pub eject: bool,
}

/// Записує вміст папки `src` (VIDEO_TS + AUDIO_TS) на диск у приводі `drive_id`.
/// Скасувати можна, виставивши `cancel` — запис перерветься якнайшвидше
/// (болванка DVD±R після цього, найпевніше, буде зіпсована).
pub fn burn(
    src: &Path,
    drive_id: &str,
    opts: &BurnOptions,
    cancel: Arc<AtomicBool>,
    on_progress: BurnCallback,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::burn(src, drive_id, opts, cancel, on_progress)
    }
    #[cfg(not(windows))]
    {
        let _ = (src, drive_id, opts, cancel, on_progress);
        Err("Burning via IMAPI2 is available only on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(volume_label("Весілля 2025"), "2025");
        assert_eq!(volume_label("my trip / day 1"), "MY_TRIP_DAY_1");
        assert_eq!(volume_label(""), "DVDINO");
        assert_eq!(volume_label("ДВД"), "DVDINO");
        assert_eq!(volume_label(&"a".repeat(50)).len(), 32);
    }
}
