//! Вбудовані шрифти меню (усі з кирилицею) і вимірювання та контури тексту.

use crate::model::FontId;
use ab_glyph::{Font, FontRef, OutlineCurve};
use std::collections::HashMap;
use std::path::Path as FsPath;
use std::sync::{Mutex, OnceLock};
use tiny_skia::{Path, PathBuilder};

const MANROPE_XBOLD: &[u8] = include_bytes!("../fonts/Manrope-ExtraBold.ttf");
const MANROPE_BOLD: &[u8] = include_bytes!("../fonts/Manrope-Bold.ttf");
const INTER: &[u8] = include_bytes!("../fonts/Inter-Bold.otf");
const SERIF: &[u8] = include_bytes!("../fonts/LiberationSerif-Bold.ttf");
const MONO: &[u8] = include_bytes!("../fonts/DejaVuSansMono-Bold.ttf");

pub struct Face {
    pub font: FontRef<'static>,
    units: f32,
    /// Висота над рядком, глибина під рядком і висота великої літери — частки розміру шрифту.
    pub ascent: f32,
    pub descent: f32,
    pub cap: f32,
}

impl Face {
    fn new(data: &'static [u8]) -> Face {
        Face::parse(data, 0).expect("вбудований шрифт")
    }

    fn parse(data: &'static [u8], index: u32) -> Option<Face> {
        let font = FontRef::try_from_slice_and_index(data, index).ok()?;
        let units = font.units_per_em().unwrap_or(1000.0);
        // Висота «H»: найвища точка контуру літери.
        let top = |c: &OutlineCurve| match c {
            OutlineCurve::Line(a, b) => a.y.max(b.y),
            OutlineCurve::Quad(a, m, b) => a.y.max(m.y).max(b.y),
            OutlineCurve::Cubic(a, m, n, b) => a.y.max(m.y).max(n.y).max(b.y),
        };
        let cap = font
            .outline(font.glyph_id('H'))
            .map(|o| o.curves.iter().map(top).fold(0.0_f32, f32::max) / units)
            .filter(|c| *c > 0.3)
            .unwrap_or(0.72);
        Some(Face { ascent: font.ascent_unscaled() / units, descent: font.descent_unscaled() / units, cap, units, font })
    }

    /// Ширина рядка в пікселях.
    pub fn width(&self, size: f32, spacing: f32, s: &str) -> f32 {
        let k = size / self.units;
        let n = s.chars().count();
        let w: f32 = s.chars().map(|c| self.font.h_advance_unscaled(self.font.glyph_id(c)) * k).sum();
        w + spacing * n.saturating_sub(1) as f32
    }

    pub fn has(&self, c: char) -> bool {
        self.font.glyph_id(c).0 != 0
    }

    /// Обрізає рядок до ширини `max`, додаючи «…».
    pub fn fit(&self, size: f32, spacing: f32, s: &str, max: f32) -> String {
        let s = s.trim();
        if self.width(size, spacing, s) <= max {
            return s.to_string();
        }
        let mut out: String = s.to_string();
        while !out.is_empty() {
            out.pop();
            let t = format!("{}…", out.trim_end());
            if self.width(size, spacing, &t) <= max {
                return t;
            }
        }
        "…".into()
    }

    /// Контури літер рядка як одна фігура.
    pub fn path(&self, size: f32, spacing: f32, x: f32, baseline: f32, s: &str) -> Option<Path> {
        let k = size / self.units;
        let mut pb = PathBuilder::new();
        let mut pen = x;
        for ch in s.chars() {
            let id = self.font.glyph_id(ch);
            if let Some(o) = self.font.outline(id) {
                let p = |q: ab_glyph::Point| (pen + q.x * k, baseline - q.y * k);
                let mut last: Option<(f32, f32)> = None;
                for c in &o.curves {
                    let (start, end) = match c {
                        OutlineCurve::Line(a, b) => (p(*a), p(*b)),
                        OutlineCurve::Quad(a, _, b) => (p(*a), p(*b)),
                        OutlineCurve::Cubic(a, _, _, b) => (p(*a), p(*b)),
                    };
                    let near = |u: (f32, f32), v: (f32, f32)| (u.0 - v.0).abs() < 0.01 && (u.1 - v.1).abs() < 0.01;
                    if !last.is_some_and(|l| near(l, start)) {
                        if last.is_some() {
                            pb.close();
                        }
                        pb.move_to(start.0, start.1);
                    }
                    match c {
                        OutlineCurve::Line(_, _) => pb.line_to(end.0, end.1),
                        OutlineCurve::Quad(_, c1, _) => {
                            let c1 = p(*c1);
                            pb.quad_to(c1.0, c1.1, end.0, end.1)
                        }
                        OutlineCurve::Cubic(_, c1, c2, _) => {
                            let (c1, c2) = (p(*c1), p(*c2));
                            pb.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1)
                        }
                    }
                    last = Some(end);
                }
                if last.is_some() {
                    pb.close();
                }
            }
            pen += self.font.h_advance_unscaled(id) * k + spacing;
        }
        pb.finish()
    }
}

struct Faces([Face; 5]);

fn faces() -> &'static Faces {
    static F: OnceLock<Faces> = OnceLock::new();
    F.get_or_init(|| Faces([Face::new(MANROPE_XBOLD), Face::new(MANROPE_BOLD), Face::new(INTER), Face::new(SERIF), Face::new(MONO)]))
}

pub fn face(id: FontId) -> &'static Face {
    let f = faces();
    match id {
        FontId::ManropeXbold => &f.0[0],
        FontId::Manrope => &f.0[1],
        FontId::Inter => &f.0[2],
        FontId::Serif => &f.0[3],
        FontId::Mono => &f.0[4],
    }
}

type Loaded = HashMap<(String, u32), Option<&'static Face>>;
static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

/// Шрифт із файлу (свій або встановлений у системі). Завантажується один раз і лишається
/// в памʼяті до кінця роботи. `None` — файлу немає або це не шрифт.
pub fn file_face(path: &str, index: u32) -> Option<&'static Face> {
    let mut g = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    *m.entry((path.to_string(), index)).or_insert_with(|| {
        let data: &'static [u8] = Box::leak(std::fs::read(path).ok()?.into_boxed_slice());
        Face::parse(data, index).map(|f| &*Box::leak(Box::new(f)))
    })
}

/// Шрифт для елемента: свій файл, якщо він є, інакше вбудований. Друге значення — `true`,
/// якщо свій файл не вдалося відкрити (тоді показуємо Manrope і попереджаємо).
pub fn resolve(id: FontId, file: Option<&str>, index: u32) -> (&'static Face, bool) {
    match file.filter(|f| !f.is_empty()) {
        None => (face(id), false),
        Some(f) => match file_face(f, index) {
            Some(face) => (face, false),
            None => (face(FontId::Manrope), true),
        },
    }
}

/// Шрифт, встановлений у системі.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledFont {
    /// Повна назва, напр. «Arial Bold».
    pub name: String,
    pub family: String,
    pub path: String,
    pub index: u32,
}

/// Шрифти з папок (на Windows — C:\Windows\Fonts і папка шрифтів користувача), за назвою.
pub fn installed_fonts(dirs: &[&FsPath]) -> Vec<InstalledFont> {
    let mut out: Vec<InstalledFont> = Vec::new();
    // Обходимо папки і вкладені папки (на Linux шрифти лежать глибше), не глибше 4 рівнів.
    let mut files = Vec::new();
    let mut stack: Vec<(std::path::PathBuf, u8)> = dirs.iter().map(|d| (d.to_path_buf(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 4 {
                    stack.push((p, depth + 1));
                }
            } else {
                files.push(p);
            }
        }
    }
    {
        for p in files {
            let ext = p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                continue;
            }
            let Ok(data) = std::fs::read(&p) else { continue };
            let n = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
            for index in 0..n {
                let Ok(f) = ttf_parser::Face::parse(&data, index) else { continue };
                let name_of = |id: u16| {
                    f.names().into_iter().filter(|n| n.name_id == id && n.is_unicode()).find_map(|n| n.to_string())
                };
                let family = name_of(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| name_of(ttf_parser::name_id::FAMILY));
                let full = name_of(ttf_parser::name_id::FULL_NAME);
                if let (Some(family), Some(name)) = (family, full.or_else(|| name_of(ttf_parser::name_id::FAMILY))) {
                    if name.starts_with('.') || out.iter().any(|o| o.name == name) {
                        continue;
                    }
                    out.push(InstalledFont { name, family, path: p.to_string_lossy().into_owned(), index });
                }
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_has_ukrainian_letters() {
        for id in [FontId::ManropeXbold, FontId::Manrope, FontId::Inter, FontId::Serif, FontId::Mono] {
            let f = face(id);
            for c in "Літо 2025 Їжак Ґанок Єнот щ ЬЮЯ →←".chars().filter(|c| !c.is_whitespace() && *c != '→' && *c != '←') {
                assert!(f.has(c), "{id:?}: no glyph for {c}");
            }
            assert!(f.ascent > 0.6 && f.descent < 0.0 && f.cap > 0.5 && f.cap < 0.9, "{id:?} {} {} {}", f.ascent, f.descent, f.cap);
            assert!(f.width(20.0, 0.0, "Hello") > 30.0);
            assert!(f.path(20.0, 0.0, 0.0, 20.0, "Їж").is_some());
        }
    }

    #[test]
    fn font_from_file_and_missing_file() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts");
        let path = format!("{dir}/Inter-Bold.otf");
        let (f, missing) = resolve(FontId::Manrope, Some(&path), 0);
        assert!(!missing && f.has('Ї') && f.width(20.0, 0.0, "Hi") > 10.0);
        let (f, missing) = resolve(FontId::Serif, Some("/no/such/font.ttf"), 0);
        assert!(missing && std::ptr::eq(f, face(FontId::Manrope)));
        let list = installed_fonts(&[FsPath::new(dir)]);
        assert!(list.iter().any(|x| x.family == "Inter" && x.path.ends_with("Inter-Bold.otf")), "{list:?}");
        assert!(list.iter().any(|x| x.family.starts_with("Manrope")));
    }

    #[test]
    fn spacing_and_fit() {
        let f = face(FontId::Manrope);
        let a = f.width(20.0, 0.0, "ABCD");
        assert!((f.width(20.0, 2.0, "ABCD") - a - 6.0).abs() < 0.01);
        let s = f.fit(20.0, 0.0, "A very long name that will not fit", 120.0);
        assert!(s.ends_with('…') && f.width(20.0, 0.0, &s) <= 120.0);
    }
}
