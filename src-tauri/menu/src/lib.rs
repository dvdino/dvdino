//! Просте меню диска (етап 3): назва, «Play all», кнопка на кожне відео, фон і підсвітка.
//!
//! Тут лише чисті функції без запуску програм, тож усе можна перевірити тестами:
//! - [`layout`] — де стоять назва й кнопки і куди веде кожна стрілка пульта;
//! - [`render_background`] — фон меню з назвою і білими підписами кнопок;
//! - [`render_subpicture`] — шар підсвітки для spumux (не більше 4 кольорів, як вимагає DVD);
//! - [`render_preview`] — те, що побачить людина на телевізорі, для сторінки Menu editor;
//! - [`spumux_xml`] і [`dvdauthor_xml`] — опис кнопок і переходів для spumux і dvdauthor.
//!
//! Меню малюється в «логічному» кадрі 720×540 з квадратними пікселями (це 4:3). На диску
//! кадр має 720×576 (PAL) або 720×480 (NTSC) — тому під час малювання кадр лише
//! розтягується чи стискається по висоті, і на телевізорі все має правильні пропорції.

use ab_glyph::{Font, FontRef, OutlineCurve};
use serde::{Deserialize, Serialize};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient,
    Rect, Shader, SpreadMode, Stroke, Transform,
};

/// Ширина й висота логічного кадру (квадратні пікселі, 4:3).
pub const W: f32 = 720.0;
pub const H: f32 = 540.0;
/// Безпечна зона телевізора: старі телевізори обрізають краї кадру, тож усе важливе — всередині.
const SAFE_X: f32 = 72.0;
const SAFE_W: f32 = W - 2.0 * SAFE_X;
const SAFE_TOP: f32 = 54.0;
const SAFE_BOTTOM: f32 = 486.0;
/// Скільки кнопок уміщує просте меню (DVD дозволяє до 36, але на одному екрані більше не прочитати).
pub const MAX_BUTTONS: usize = 18;

const BOLD: &[u8] = include_bytes!("../fonts/Manrope-Bold.ttf");
const XBOLD: &[u8] = include_bytes!("../fonts/Manrope-ExtraBold.ttf");

/// Темний текст на підсвітці — той самий, що на лаймових кнопках у програмі.
pub const INK: [u8; 3] = [0x0F, 0x1A, 0x00];
pub const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
pub const LIME: [u8; 3] = [0xAE, 0xFF, 0x00];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Night,
    Graphite,
    Ocean,
    Forest,
    Plum,
}

/// Що робити, коли відео (не «Play all») закінчилося.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum After {
    /// Повернутися в меню (на кнопку цього відео).
    Menu,
    /// Грати наступне відео; після останнього — у меню.
    Next,
}

/// Вміст і вигляд меню.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Menu {
    pub title: String,
    pub play_all: bool,
    /// Підпис кнопки «Play all» (мова інтерфейсу).
    pub play_all_label: String,
    /// Підписи кнопок відео; порожньо — кнопок на кожне відео немає.
    pub items: Vec<String>,
    pub preset: Preset,
    /// Колір підсвітки, наприклад "#AEFF00".
    pub highlight: String,
}

impl Menu {
    pub fn highlight_rgb(&self) -> [u8; 3] {
        parse_hex(&self.highlight).unwrap_or(LIME)
    }
    /// Колір кнопки в мить натискання: білий, а якщо підсвітка й так біла — лайм.
    pub fn select_rgb(&self) -> [u8; 3] {
        if self.highlight_rgb() == WHITE {
            LIME
        } else {
            WHITE
        }
    }
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([v(0)?, v(2)?, v(4)?])
}

// ── Розкладка ──────────────────────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    pub label: String,
    /// Кнопка «Play all» (з трикутником «▶»).
    pub play: bool,
    /// Плашка підсвітки в логічному кадрі 720×540.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(skip)]
    text_x: f32,
    #[serde(skip)]
    baseline: f32,
    #[serde(skip)]
    size: f32,
    /// Куди ведуть стрілки пульта (номери кнопок з 0).
    pub up: usize,
    pub down: usize,
    pub left: usize,
    pub right: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    #[serde(skip)]
    title: Option<(String, f32, f32)>,
    pub buttons: Vec<Button>,
    pub columns: usize,
}

struct Fonts {
    bold: FontRef<'static>,
    xbold: FontRef<'static>,
}

fn fonts() -> Fonts {
    Fonts {
        bold: FontRef::try_from_slice(BOLD).expect("вбудований шрифт Manrope Bold"),
        xbold: FontRef::try_from_slice(XBOLD).expect("вбудований шрифт Manrope ExtraBold"),
    }
}

fn units(f: &FontRef) -> f32 {
    f.units_per_em().unwrap_or(1000.0)
}

/// Ширина рядка в пікселях.
fn text_width(f: &FontRef, size: f32, s: &str) -> f32 {
    let k = size / units(f);
    s.chars().map(|c| f.h_advance_unscaled(f.glyph_id(c)) * k).sum()
}

/// Обрізає рядок до ширини `max`, додаючи «…».
fn fit(f: &FontRef, size: f32, s: &str, max: f32) -> String {
    let s = s.trim();
    if text_width(f, size, s) <= max {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() {
        out.pop();
        let t = format!("{}…", out.trim_end());
        if text_width(f, size, &t) <= max {
            return t;
        }
    }
    "…".into()
}

/// Розставляє назву й кнопки. Кнопки йдуть стовпцями зверху вниз; якщо в один стовпець не
/// вміщаються навіть дрібнішим шрифтом — у два чи три.
pub fn layout(m: &Menu) -> Result<Layout, String> {
    let f = fonts();
    let mut labels: Vec<(String, bool)> = Vec::new();
    if m.play_all {
        labels.push((m.play_all_label.clone(), true));
    }
    labels.extend(m.items.iter().map(|s| (s.clone(), false)));
    let n = labels.len();
    if n == 0 {
        return Err("The menu needs at least one button".into());
    }
    if n > MAX_BUTTONS {
        return Err(format!("The menu fits up to {MAX_BUTTONS} buttons, this one has {n}"));
    }

    let title_text = m.title.trim();
    let title = if title_text.is_empty() {
        None
    } else {
        let mut size = 54.0;
        let w = text_width(&f.xbold, size, title_text);
        if w > SAFE_W {
            size = (size * SAFE_W / w).max(32.0);
        }
        Some((fit(&f.xbold, size, title_text, SAFE_W), size, 132.0))
    };
    let top = if title.is_some() { 205.0 } else { SAFE_TOP + 20.0 };
    let avail = SAFE_BOTTOM - top;

    // Розмір шрифту s: плашка 44·s/26, крок рядків 58·s/26 (як на превʼю).
    let mut pick = None;
    'outer: for cols in 1..=3usize {
        let rows = n.div_ceil(cols);
        let min = if cols == 1 { 20 } else { 18 };
        for s in (min..=26).rev() {
            let s = s as f32;
            let h = 44.0 * s / 26.0;
            let step = 58.0 * s / 26.0;
            if (rows as f32 - 1.0) * step + h <= avail {
                pick = Some((cols, rows, s, h, step));
                break 'outer;
            }
        }
    }
    let (cols, rows, size, h, step) = pick.ok_or("Too many buttons for one menu")?;
    let gap = 24.0;
    let colw = (SAFE_W + gap) / cols as f32 - gap;
    let pad = 20.0 * size / 26.0;
    let icon = size * 0.65;
    let icon_gap = size * 0.5;

    let mut buttons = Vec::with_capacity(n);
    for (i, (label, play)) in labels.into_iter().enumerate() {
        let c = i / rows;
        let r = i % rows;
        let x = SAFE_X + c as f32 * (colw + gap);
        let y = top + r as f32 * step;
        let lead = if play { icon + icon_gap } else { 0.0 };
        let label = fit(&f.bold, size, &label, colw - 2.0 * pad - lead);
        let w = text_width(&f.bold, size, &label) + lead + 2.0 * pad;
        buttons.push(Button {
            label,
            play,
            x,
            y,
            w,
            h,
            text_x: x + pad,
            baseline: y + h * 31.0 / 44.0,
            size,
            up: 0,
            down: 0,
            left: 0,
            right: 0,
        });
    }
    // Стрілки: вгору/вниз — по колу в межах стовпця, ліворуч/праворуч — у сусідній стовпець.
    let in_col = |c: usize| -> usize { n.saturating_sub(c * rows).min(rows) };
    for (i, b) in buttons.iter_mut().enumerate() {
        let c = i / rows;
        let r = i % rows;
        let len = in_col(c);
        b.up = c * rows + (r + len - 1) % len;
        b.down = c * rows + (r + 1) % len;
        b.left = if c > 0 { (c - 1) * rows + r.min(in_col(c - 1) - 1) } else { i };
        b.right = if c + 1 < cols && in_col(c + 1) > 0 { (c + 1) * rows + r.min(in_col(c + 1) - 1) } else { i };
    }
    Ok(Layout { title, buttons, columns: cols })
}

// ── Малювання ──────────────────────────────────────────────

fn color(rgb: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn hex(s: &str, a: f32) -> Color {
    color(parse_hex(s).unwrap_or([0, 0, 0]), a)
}

fn solid(c: Color, aa: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = aa;
    p
}

fn shader_paint(s: Shader<'static>) -> Paint<'static> {
    Paint { shader: s, anti_alias: true, ..Paint::default() }
}

fn full_rect() -> Rect {
    Rect::from_xywh(0.0, 0.0, W, H).unwrap()
}

fn linear(x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, Color)]) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x1, y1),
        stops.iter().map(|(p, c)| GradientStop::new(*p, *c)).collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("градієнт")
}

fn radial(cx: f32, cy: f32, r: f32, stops: &[(f32, Color)]) -> Shader<'static> {
    RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        r,
        stops.iter().map(|(p, c)| GradientStop::new(*p, *c)).collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("градієнт")
}

fn circle(cx: f32, cy: f32, r: f32) -> Path {
    PathBuilder::from_circle(cx, cy, r).expect("коло")
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish().expect("заокруглений прямокутник")
}

/// Контури літер рядка як одна фігура (щоб її можна було розтягнути під кадр PAL/NTSC).
fn text_path(f: &FontRef, size: f32, x: f32, baseline: f32, s: &str) -> Option<Path> {
    let k = size / units(f);
    let mut pb = PathBuilder::new();
    let mut pen = x;
    for ch in s.chars() {
        let id = f.glyph_id(ch);
        if let Some(o) = f.outline(id) {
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
        pen += f.h_advance_unscaled(id) * k;
    }
    pb.finish()
}

fn play_icon(x: f32, baseline: f32, size: f32) -> Path {
    // Трикутник «▶» висотою з велику літеру.
    let h = size * 0.74;
    let w = size * 0.65;
    let top = baseline - h;
    let mut pb = PathBuilder::new();
    pb.move_to(x, top);
    pb.line_to(x + w, top + h / 2.0);
    pb.line_to(x, baseline);
    pb.close();
    pb.finish().expect("трикутник")
}

fn draw_preset(pm: &mut Pixmap, preset: Preset, t: Transform) {
    let r = full_rect();
    let (a, b, glow, gx, gy, ga): (&str, &str, &str, f32, f32, f32) = match preset {
        Preset::Night => ("#0B0C0E", "#101614", "#AEFF00", 0.86, 0.92, 0.22),
        Preset::Graphite => ("#2E2E35", "#141416", "#FFFFFF", 0.15, 0.1, 0.07),
        Preset::Ocean => ("#0B3A5E", "#06121F", "#3DD9FF", 0.85, 0.9, 0.16),
        Preset::Forest => ("#0F3B2B", "#07140F", "#2EE6A6", 0.85, 0.9, 0.14),
        Preset::Plum => ("#3B1442", "#120616", "#FF6BD5", 0.85, 0.9, 0.13),
    };
    let base = if preset == Preset::Night {
        linear(0.0, 0.0, W, H, &[(0.0, hex(a, 1.0)), (1.0, hex(b, 1.0))])
    } else {
        linear(0.0, 0.0, 0.0, H, &[(0.0, hex(a, 1.0)), (1.0, hex(b, 1.0))])
    };
    pm.fill_rect(r, &shader_paint(base), t, None);
    let g = radial(gx * W, gy * H, 0.62 * 900.0, &[(0.0, hex(glow, ga)), (0.55, hex(glow, ga * 0.28)), (1.0, hex(glow, 0.0))]);
    pm.fill_rect(r, &shader_paint(g), t, None);
    if preset == Preset::Night {
        // Тонкі кола праворуч — лише прикраса.
        let st = Stroke { width: 2.0, ..Stroke::default() };
        for rad in [150.0, 60.0] {
            pm.stroke_path(&circle(610.0, 300.0, rad), &solid(hex("#AEFF00", 0.07), true), &st, t, None);
        }
        let wide = Stroke { width: 30.0, ..Stroke::default() };
        pm.stroke_path(&circle(610.0, 300.0, 105.0), &solid(hex("#FFFFFF", 0.04), true), &wide, t, None);
    }
}

fn draw_picture(pm: &mut Pixmap, pic: &Pixmap, t: Transform) {
    // Фото вже підготовлене під 720×540 (FFmpeg обрізає його під 4:3); підганяємо про всяк випадок.
    let sx = W / pic.width() as f32;
    let sy = H / pic.height() as f32;
    let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    pm.draw_pixmap(0, 0, pic.as_ref(), &paint, t.pre_scale(sx, sy), None);
    // Затемнення зліва, щоб білий текст читався на будь-якому фото.
    let dim = linear(0.0, 0.0, W, 0.0, &[(0.0, hex("#000000", 0.72)), (0.55, hex("#000000", 0.35)), (1.0, hex("#000000", 0.05))]);
    pm.fill_rect(full_rect(), &shader_paint(dim), t, None);
}

fn scale_for(height: u32) -> Transform {
    Transform::from_scale(1.0, height as f32 / H)
}

/// Фон меню з назвою і білими підписами кнопок. `height` — 540 для перегляду, 576 (PAL) чи 480 (NTSC) для диска.
pub fn render_background(m: &Menu, lay: &Layout, picture: Option<&Pixmap>, height: u32) -> Pixmap {
    let f = fonts();
    let mut pm = Pixmap::new(W as u32, height).expect("кадр");
    let t = scale_for(height);
    match picture {
        Some(p) => draw_picture(&mut pm, p, t),
        None => draw_preset(&mut pm, m.preset, t),
    }
    let white = solid(color(WHITE, 1.0), true);
    if let Some((s, size, base)) = &lay.title {
        if let Some(p) = text_path(&f.xbold, *size, SAFE_X, *base, s) {
            pm.fill_path(&p, &white, FillRule::Winding, t, None);
        }
        pm.fill_path(&rounded(SAFE_X, 154.0, 44.0, 5.0, 2.5), &solid(color(m.highlight_rgb(), 1.0), true), FillRule::Winding, t, None);
    }
    for b in &lay.buttons {
        draw_label(&mut pm, &f, b, &white, t);
    }
    pm
}

fn draw_label(pm: &mut Pixmap, f: &Fonts, b: &Button, paint: &Paint, t: Transform) {
    let mut x = b.text_x;
    if b.play {
        pm.fill_path(&play_icon(x, b.baseline, b.size), paint, FillRule::Winding, t, None);
        x += b.size * 0.65 + b.size * 0.5;
    }
    if let Some(p) = text_path(&f.bold, b.size, x, b.baseline, &b.label) {
        pm.fill_path(&p, paint, FillRule::Winding, t, None);
    }
}

/// Шар підсвітки для spumux: плашки всіх кнопок кольору `fill` з темним текстом.
/// DVD показує підсвітку лише 4 кольорами (разом із прозорим), тож згладжування замінюємо
/// одним проміжним кольором між плашкою і текстом. `only` — малювати лише одну кнопку (для перегляду).
pub fn render_subpicture(lay: &Layout, fill: [u8; 3], height: u32, only: Option<usize>) -> Pixmap {
    let f = fonts();
    let t = scale_for(height);
    let w = W as u32;
    let mut pill = Pixmap::new(w, height).expect("кадр");
    let mut text = Pixmap::new(w, height).expect("кадр");
    let white = solid(color(WHITE, 1.0), true);
    for (i, b) in lay.buttons.iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        pill.fill_path(&rounded(b.x, b.y, b.w, b.h, b.h / 2.0), &white, FillRule::Winding, t, None);
        draw_label(&mut text, &f, b, &white, t);
    }
    let mid = [
        ((u16::from(fill[0]) + u16::from(INK[0])) / 2) as u8,
        ((u16::from(fill[1]) + u16::from(INK[1])) / 2) as u8,
        ((u16::from(fill[2]) + u16::from(INK[2])) / 2) as u8,
    ];
    let mut out = Pixmap::new(w, height).expect("кадр");
    let (pp, tp) = (pill.pixels(), text.pixels());
    for (i, px) in out.pixels_mut().iter_mut().enumerate() {
        let pa = pp[i].alpha();
        let ta = tp[i].alpha();
        let rgb = if pa < 128 {
            None
        } else if ta >= 170 {
            Some(INK)
        } else if ta >= 70 {
            Some(mid)
        } else {
            Some(fill)
        };
        if let Some(c) = rgb {
            *px = tiny_skia::PremultipliedColorU8::from_rgba(c[0], c[1], c[2], 255).expect("колір");
        }
    }
    out
}

/// Як меню виглядатиме на телевізорі з підсвіченою кнопкою `selected` (логічний кадр 720×540).
pub fn render_preview(m: &Menu, lay: &Layout, picture: Option<&Pixmap>, selected: Option<usize>, pressed: bool) -> Pixmap {
    let mut pm = render_background(m, lay, picture, H as u32);
    if let Some(i) = selected.filter(|i| *i < lay.buttons.len()) {
        let fill = if pressed { m.select_rgb() } else { m.highlight_rgb() };
        let sub = render_subpicture(lay, fill, H as u32, Some(i));
        pm.draw_pixmap(0, 0, sub.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    pm
}

/// PNG як `data:image/png;base64,…` — для показу в інтерфейсі.
pub fn png_data_url(p: &Pixmap) -> Result<String, String> {
    let png = p.encode_png().map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", base64(&png)))
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

// ── spumux і dvdauthor ─────────────────────────────────────

/// Прямокутник кнопки в пікселях диска (парні координати — так надійніше для spumux).
pub fn button_rect(b: &Button, height: u32) -> (u32, u32, u32, u32) {
    let k = height as f32 / H;
    let even_down = |v: f32| ((v.floor().max(0.0) as u32) / 2) * 2;
    let even_up = |v: f32, max: u32| (v.ceil() as u32).div_ceil(2).saturating_mul(2).min(max - 2);
    let x0 = even_down(b.x - 1.0);
    let x1 = even_up(b.x + b.w + 1.0, W as u32);
    let y0 = even_down(b.y * k - 1.0);
    let y1 = even_up((b.y + b.h) * k + 1.0, height);
    (x0, y0, x1, y1)
}

fn bname(i: usize) -> String {
    format!("b{}", i + 1)
}

/// Опис кнопок для spumux: картинки підсвітки (`highlight`) і натискання (`select`).
pub fn spumux_xml(lay: &Layout, height: u32, highlight: &str, select: &str) -> String {
    let fmt = if height == 576 { "PAL" } else { "NTSC" };
    let mut x = format!(
        "<subpictures format=\"{fmt}\">\n  <stream>\n    <spu force=\"yes\" start=\"00:00:00.00\" highlight=\"{highlight}\" select=\"{select}\">\n"
    );
    for (i, b) in lay.buttons.iter().enumerate() {
        let (x0, y0, x1, y1) = button_rect(b, height);
        x.push_str(&format!(
            "      <button name=\"{}\" x0=\"{x0}\" y0=\"{y0}\" x1=\"{x1}\" y1=\"{y1}\" up=\"{}\" down=\"{}\" left=\"{}\" right=\"{}\" />\n",
            bname(i),
            bname(b.up),
            bname(b.down),
            bname(b.left),
            bname(b.right)
        ));
    }
    x.push_str("    </spu>\n  </stream>\n</subpictures>\n");
    x
}

/// Одне відео на диску: файл MPEG і початки глав ("0:00:00,0:05:00").
pub struct TitleRef {
    pub file: String,
    pub chapters: String,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// XML для dvdauthor: диск із меню.
///
/// Регістри плеєра: g1 = 1 — зараз грає «Play all»; g2 — кнопка, на яку повернутися в меню
/// (номер × 1024, так плеєр зберігає підсвічену кнопку).
pub fn dvdauthor_xml(dest: &str, format: &str, menu_vob: &str, titles: &[TitleRef], m: &Menu, after: After) -> String {
    let n = titles.len();
    let first_video = usize::from(m.play_all); // номер (з 0) кнопки першого відео
    let per_video = !m.items.is_empty();
    let mut x = format!("<dvdauthor dest=\"{}\">\n", xml_escape(dest));
    x.push_str("  <vmgm>\n    <fpc>jump titleset 1 menu;</fpc>\n  </vmgm>\n");
    x.push_str("  <titleset>\n    <menus>\n");
    x.push_str(&format!("      <video format=\"{format}\" aspect=\"4:3\" />\n      <audio format=\"ac3\" />\n"));
    x.push_str("      <pgc entry=\"root\">\n        <pre>if (g2 ge 1024) button = g2;</pre>\n");
    let mut b = 0;
    if m.play_all {
        b += 1;
        x.push_str(&format!("        <button name=\"{}\">g1 = 1; jump title 1;</button>\n", bname(b - 1)));
    }
    if per_video {
        for i in 0..n {
            b += 1;
            x.push_str(&format!("        <button name=\"{}\">g1 = 0; jump title {};</button>\n", bname(b - 1), i + 1));
        }
    }
    x.push_str(&format!("        <vob file=\"{}\" pause=\"inf\" />\n", xml_escape(menu_vob)));
    x.push_str("      </pgc>\n    </menus>\n    <titles>\n");
    x.push_str(&format!("      <video format=\"{format}\" aspect=\"4:3\" />\n      <audio format=\"ac3\" />\n"));
    for (i, t) in titles.iter().enumerate() {
        // Кнопка, яку підсвітити після повернення в меню.
        let own = if per_video { first_video + i } else { 0 };
        let own_reg = (own + 1) * 1024;
        let post = if i + 1 < n {
            if after == After::Next || !per_video {
                format!("jump title {};", i + 2)
            } else {
                format!("if (g1 eq 1) jump title {}; g2 = {own_reg}; call menu;", i + 2)
            }
        } else if m.play_all {
            let back = if after == After::Next || !per_video { 1024 } else { own_reg };
            format!("g2 = {back}; if (g1 eq 1) g2 = 1024; g1 = 0; call menu;")
        } else {
            format!("g2 = {own_reg}; call menu;")
        };
        x.push_str(&format!(
            "      <pgc>\n        <vob file=\"{}\" chapters=\"{}\" />\n        <post>{post}</post>\n      </pgc>\n",
            xml_escape(&t.file),
            t.chapters
        ));
    }
    x.push_str("    </titles>\n  </titleset>\n</dvdauthor>\n");
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn menu(n: usize) -> Menu {
        Menu {
            title: "Summer 2025".into(),
            play_all: true,
            play_all_label: "Play all".into(),
            items: (1..=n).map(|i| format!("Video number {i}")).collect(),
            preset: Preset::Night,
            highlight: "#AEFF00".into(),
        }
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn hex_colors() {
        assert_eq!(parse_hex("#AEFF00"), Some([0xAE, 0xFF, 0]));
        assert_eq!(parse_hex("AEFF00"), None);
        assert_eq!(parse_hex("#ГГГГГГ"), None);
        let mut m = menu(1);
        assert_eq!(m.select_rgb(), WHITE);
        m.highlight = "#FFFFFF".into();
        assert_eq!(m.select_rgb(), LIME);
    }

    #[test]
    fn three_videos_one_column_inside_safe_area() {
        let l = layout(&menu(3)).unwrap();
        assert_eq!(l.columns, 1);
        assert_eq!(l.buttons.len(), 4);
        assert!(l.buttons[0].play);
        for b in &l.buttons {
            assert!(b.x >= SAFE_X && b.x + b.w <= W - SAFE_X + 0.5, "{b:?}");
            assert!(b.y >= SAFE_TOP && b.y + b.h <= SAFE_BOTTOM, "{b:?}");
            assert_eq!(b.size, 26.0);
        }
        // Стрілки по колу.
        assert_eq!(l.buttons[0].up, 3);
        assert_eq!(l.buttons[3].down, 0);
        assert_eq!(l.buttons[1].left, 1);
    }

    #[test]
    fn many_videos_go_to_columns() {
        let l = layout(&menu(9)).unwrap();
        assert_eq!(l.columns, 2);
        assert_eq!(l.buttons.len(), 10);
        // 10 кнопок у 2 стовпцях по 5: праворуч від 1-ї — 6-та.
        assert_eq!(l.buttons[0].right, 5);
        assert_eq!(l.buttons[5].left, 0);
        assert_eq!(l.buttons[9].down, 5);
        let l = layout(&menu(17)).unwrap();
        assert!(l.columns >= 2);
        for b in &l.buttons {
            assert!(b.y + b.h <= SAFE_BOTTOM && b.x + b.w <= W - SAFE_X + 0.5, "{b:?}");
        }
        assert!(layout(&menu(18)).is_err());
        let mut m = menu(0);
        m.play_all = false;
        assert!(layout(&m).is_err());
    }

    #[test]
    fn long_names_are_shortened() {
        let mut m = menu(1);
        m.items = vec!["A very very very long name of a family video from the summer holidays.mp4".into()];
        let l = layout(&m).unwrap();
        let b = &l.buttons[1];
        assert!(b.label.ends_with('…'), "{}", b.label);
        assert!(b.x + b.w <= W - SAFE_X + 0.5);
    }

    #[test]
    fn cyrillic_labels_have_glyphs() {
        let f = fonts();
        for c in "Літо 2025 Їжак Ґанок ЄЄ щ".chars().filter(|c| !c.is_whitespace()) {
            assert_ne!(f.bold.glyph_id(c).0, 0, "no glyph for {c}");
        }
    }

    #[test]
    fn subpicture_has_at_most_four_colors() {
        let m = menu(3);
        let l = layout(&m).unwrap();
        for h in [576, 480] {
            let s = render_subpicture(&l, m.highlight_rgb(), h, None);
            let colors: HashSet<[u8; 4]> =
                s.pixels().iter().map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).collect();
            assert!(colors.len() <= 4, "{} colors: {colors:?}", colors.len());
            assert!(colors.contains(&[0xAE, 0xFF, 0, 255]));
            assert!(colors.contains(&[INK[0], INK[1], INK[2], 255]));
        }
    }

    #[test]
    fn background_and_preview_render() {
        let m = menu(3);
        let l = layout(&m).unwrap();
        let bg = render_background(&m, &l, None, 576);
        assert_eq!((bg.width(), bg.height()), (720, 576));
        // Підпис кнопки — білий текст на темному фоні.
        let b = &l.buttons[1];
        let y = (b.baseline - 6.0) * 576.0 / 540.0;
        let row: Vec<_> = (b.text_x as u32..(b.x + b.w) as u32).map(|x| bg.pixel(x, y as u32).unwrap()).collect();
        assert!(row.iter().any(|p| p.red() > 230 && p.green() > 230), "no white text in the row");
        let pv = render_preview(&m, &l, None, Some(0), false);
        let p = pv.pixel((l.buttons[0].x + 4.0) as u32, (l.buttons[0].y + l.buttons[0].h / 2.0) as u32).unwrap();
        assert_eq!([p.red(), p.green(), p.blue()], [0xAE, 0xFF, 0]);
        for preset in [Preset::Graphite, Preset::Ocean, Preset::Forest, Preset::Plum] {
            let mut m = m.clone();
            m.preset = preset;
            render_background(&m, &l, None, 480);
        }
        let pic = Pixmap::new(720, 540).unwrap();
        render_background(&m, &l, Some(&pic), 480);
    }

    #[test]
    fn spumux_rects_are_even_and_do_not_overlap() {
        let l = layout(&menu(9)).unwrap();
        let x = spumux_xml(&l, 576, "hl.png", "sel.png");
        assert!(x.contains("format=\"PAL\""));
        assert!(x.contains("highlight=\"hl.png\" select=\"sel.png\""));
        let rects: Vec<_> = l.buttons.iter().map(|b| button_rect(b, 576)).collect();
        for (i, a) in rects.iter().enumerate() {
            assert!(a.0 % 2 == 0 && a.1 % 2 == 0 && a.2 % 2 == 0 && a.3 % 2 == 0, "{a:?}");
            assert!(a.2 < 720 && a.3 < 576);
            for b in &rects[i + 1..] {
                let overlap = a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3;
                assert!(!overlap, "{a:?} {b:?}");
            }
        }
        assert!(x.contains("<button name=\"b1\""));
        assert!(x.contains("name=\"b10\""));
    }

    fn titles(n: usize) -> Vec<TitleRef> {
        (1..=n).map(|i| TitleRef { file: format!("t{i:02}.mpg"), chapters: "0:00:00".into() }).collect()
    }

    #[test]
    fn dvdauthor_menu_and_play_all() {
        let m = menu(3);
        let x = dvdauthor_xml("dvd", "pal", "menu.mpg", &titles(3), &m, After::Menu);
        assert!(x.contains("<fpc>jump titleset 1 menu;</fpc>"));
        assert!(x.contains("<button name=\"b1\">g1 = 1; jump title 1;</button>"));
        assert!(x.contains("<button name=\"b4\">g1 = 0; jump title 3;</button>"));
        assert!(x.contains("<vob file=\"menu.mpg\" pause=\"inf\" />"));
        // Відео 1: у «Play all» — далі, інакше — назад у меню на кнопку b2.
        assert!(x.contains("<post>if (g1 eq 1) jump title 2; g2 = 2048; call menu;</post>"));
        // Останнє: після «Play all» — на кнопку «Play all».
        assert!(x.contains("<post>g2 = 4096; if (g1 eq 1) g2 = 1024; g1 = 0; call menu;</post>"));
        assert!(x.contains("format=\"pal\" aspect=\"4:3\""));
    }

    #[test]
    fn dvdauthor_next_video_and_no_play_all() {
        let m = menu(2);
        let x = dvdauthor_xml("dvd", "ntsc", "menu.mpg", &titles(2), &m, After::Next);
        assert!(x.contains("<post>jump title 2;</post>"));
        assert!(x.contains("<post>g2 = 1024; if (g1 eq 1) g2 = 1024; g1 = 0; call menu;</post>"));
        let mut m = menu(2);
        m.play_all = false;
        let x = dvdauthor_xml("dvd", "ntsc", "menu.mpg", &titles(2), &m, After::Menu);
        assert!(x.contains("<button name=\"b1\">g1 = 0; jump title 1;</button>"));
        assert!(x.contains("<post>g2 = 2048; call menu;</post>"));
        // Лише «Play all», без кнопок відео.
        let mut m = menu(0);
        m.items.clear();
        let x = dvdauthor_xml("dvd", "pal", "menu.mpg", &titles(2), &m, After::Menu);
        assert!(x.contains("<post>jump title 2;</post>"));
        assert!(!x.contains("name=\"b2\""));
    }

    #[test]
    fn menu_from_frontend_json() {
        let m: Menu = serde_json::from_str(
            r##"{"title":"Літо","playAll":true,"playAllLabel":"Play all","items":["A"],"preset":"ocean","highlight":"#3DD9FF"}"##,
        )
        .unwrap();
        assert_eq!(m.preset, Preset::Ocean);
        assert_eq!(m.highlight_rgb(), [0x3D, 0xD9, 0xFF]);
    }
}
