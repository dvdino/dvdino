//! Малювання сторінок меню: фон (з усіма написами й кадрами) і шар підсвітки для spumux.
//!
//! Малюємо в логічному кадрі 720×540 і лише розтягуємо по висоті під кадр диска
//! 720×576 (PAL) чи 720×480 (NTSC), тож на телевізорі пропорції правильні.

use crate::fonts::face;
use crate::layout::{Item, ItemKind, Page, H, W};
use crate::model::{Anim, Background, Frame, Icon, Look, Preset};
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient,
    Rect, Shader, SpreadMode, Stroke, Transform,
};

/// Темний текст на плашці — той самий, що на лаймових кнопках у програмі.
pub const INK: [u8; 3] = [0x0F, 0x1A, 0x00];
pub const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
pub const LIME: [u8; 3] = [0xAE, 0xFF, 0x00];

/// Підготовлені фото (720×540) і кадри для кнопок глав.
#[derive(Default)]
pub struct Assets {
    pub pictures: HashMap<String, Pixmap>,
    /// Перший кадр свого відео-фону (720×540) — для перегляду; ключ — шлях до відео.
    pub video_frames: HashMap<String, Pixmap>,
    /// Ключ — (номер відео, час у мілісекундах).
    pub thumbs: HashMap<(usize, u64), Pixmap>,
}

pub fn thumb_key(video: usize, at: f64) -> (usize, u64) {
    (video, (at.max(0.0) * 1000.0).round() as u64)
}

/// Колір, яким кнопка «спалахує» в мить натискання: білий, а якщо підсвітка й так біла — лайм.
pub fn select_rgb(highlight: [u8; 3]) -> [u8; 3] {
    if highlight == WHITE {
        LIME
    } else {
        WHITE
    }
}

fn color(rgb: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn hex(s: &str, a: f32) -> Color {
    color(crate::layout::parse_hex(s).unwrap_or([0, 0, 0]), a)
}

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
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

/// Обрис кадру за видом рамки; `grow` — на скільки ширший (для рамки підсвітки).
fn frame_path(frame: Frame, x: f32, y: f32, w: f32, h: f32, grow: f32) -> Path {
    let (x, y, w, h) = (x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow);
    match frame {
        Frame::Rounded => rounded(x, y, w, h, 6.0 + grow),
        Frame::Square => rounded(x, y, w, h, if grow > 0.0 { 2.0 } else { 0.0 }),
        Frame::Photo => rounded(x, y, w, h, 2.0 + grow * 0.4),
        Frame::Circle => circle(x + w / 2.0, y + h / 2.0, w.min(h).max(2.0) / 2.0),
    }
}

pub(crate) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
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

fn play_icon(x: f32, baseline: f32, size: f32) -> Path {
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

/// Стрілка ← чи → як контур (обведена лінія).
fn arrow_icon(x: f32, cy: f32, size: f32, left: bool) -> Path {
    let a = size * 0.62;
    let mut pb = PathBuilder::new();
    if left {
        pb.move_to(x + a, cy);
        pb.line_to(x, cy);
        pb.move_to(x + a * 0.45, cy - a * 0.42);
        pb.line_to(x, cy);
        pb.line_to(x + a * 0.45, cy + a * 0.42);
    } else {
        pb.move_to(x, cy);
        pb.line_to(x + a, cy);
        pb.move_to(x + a * 0.55, cy - a * 0.42);
        pb.line_to(x + a, cy);
        pb.line_to(x + a * 0.55, cy + a * 0.42);
    }
    pb.finish().expect("стрілка")
}

fn arrow_stroke(size: f32) -> Stroke {
    Stroke { width: (size * 0.11).max(1.5), line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() }
}

fn glow_at(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: &str, a: f32, t: Transform) {
    let g = radial(cx, cy, r.max(1.0), &[(0.0, hex(c, a)), (1.0, hex(c, 0.0))]);
    pm.fill_rect(full_rect(), &shader_paint(g), t, None);
}

fn fill_linear(pm: &mut Pixmap, diag: bool, stops: &[(f32, &str)], t: Transform) {
    let st: Vec<(f32, Color)> = stops.iter().map(|(p, c)| (*p, hex(c, 1.0))).collect();
    let sh = if diag { linear(0.0, 0.0, W, H, &st) } else { linear(0.0, 0.0, 0.0, H, &st) };
    pm.fill_rect(full_rect(), &shader_paint(sh), t, None);
}

fn draw_preset(pm: &mut Pixmap, preset: Preset, t: Transform) {
    let r = full_rect();
    let old = match preset {
        Preset::Night => Some(("#0B0C0E", "#101614", "#AEFF00", 0.86, 0.92, 0.22)),
        Preset::Graphite => Some(("#2E2E35", "#141416", "#FFFFFF", 0.15, 0.1, 0.07)),
        Preset::Ocean => Some(("#0B3A5E", "#06121F", "#3DD9FF", 0.85, 0.9, 0.16)),
        Preset::Forest => Some(("#0F3B2B", "#07140F", "#2EE6A6", 0.85, 0.9, 0.14)),
        Preset::Plum => Some(("#3B1442", "#120616", "#FF6BD5", 0.85, 0.9, 0.13)),
        _ => None,
    };
    if let Some((a, b, glow, gx, gy, ga)) = old {
        let base = if preset == Preset::Night {
            linear(0.0, 0.0, W, H, &[(0.0, hex(a, 1.0)), (1.0, hex(b, 1.0))])
        } else {
            linear(0.0, 0.0, 0.0, H, &[(0.0, hex(a, 1.0)), (1.0, hex(b, 1.0))])
        };
        pm.fill_rect(r, &shader_paint(base), t, None);
        let g = radial(gx * W, gy * H, 0.62 * 900.0, &[(0.0, hex(glow, ga)), (0.55, hex(glow, ga * 0.28)), (1.0, hex(glow, 0.0))]);
        pm.fill_rect(r, &shader_paint(g), t, None);
        if preset == Preset::Night {
            let st = Stroke { width: 2.0, ..Stroke::default() };
            for rad in [150.0, 60.0] {
                pm.stroke_path(&circle(610.0, 300.0, rad), &solid(hex("#AEFF00", 0.07)), &st, t, None);
            }
            let wide = Stroke { width: 30.0, ..Stroke::default() };
            pm.stroke_path(&circle(610.0, 300.0, 105.0), &solid(hex("#FFFFFF", 0.04)), &wide, t, None);
        }
        return;
    }
    match preset {
        Preset::Sunset => {
            fill_linear(pm, false, &[(0.0, "#FF9A5A"), (1.0, "#5B2A6E")], t);
            glow_at(pm, 0.3 * W, 0.6 * H, 0.5 * W, "#FFD27A", 0.5, t);
        }
        Preset::Aurora => {
            fill_linear(pm, false, &[(0.0, "#06121A"), (1.0, "#0A0A14")], t);
            glow_at(pm, 0.3 * W, 0.3 * H, 0.6 * W, "#2EE6A6", 0.35, t);
            glow_at(pm, 0.75 * W, 0.45 * H, 0.6 * W, "#8C6BFF", 0.3, t);
        }
        Preset::Midnight => {
            fill_linear(pm, false, &[(0.0, "#0E1F45"), (1.0, "#061024")], t);
            glow_at(pm, 560.0, 90.0, 300.0, "#7FB8FF", 0.18, t);
            let mut rng = Rng::new(2);
            for _ in 0..70 {
                let (x, y, rr) = (rng.unit() * W, rng.unit() * H, 0.7 + rng.unit() * 1.3);
                pm.fill_path(&circle(x, y, rr), &solid(hex("#FFFFFF", 0.35 + rng.unit() * 0.45)), FillRule::Winding, t, None);
            }
        }
        Preset::Ember => {
            fill_linear(pm, false, &[(0.0, "#2A0A06"), (1.0, "#0C0302")], t);
            glow_at(pm, 0.5 * W, H, 0.8 * W, "#FF5A1F", 0.45, t);
        }
        Preset::Dots => {
            pm.fill_rect(r, &solid(hex("#141416", 1.0)), t, None);
            let dot = solid(hex("#3A3A42", 1.0));
            let mut y = 9.0;
            while y < H {
                let mut x = 9.0;
                while x < W {
                    pm.fill_path(&circle(x, y, 1.6), &dot, FillRule::Winding, t, None);
                    x += 18.0;
                }
                y += 18.0;
            }
        }
        Preset::Stripes => {
            pm.fill_rect(r, &solid(hex("#1B1B20", 1.0)), t, None);
            let st = Stroke { width: 9.0, ..Stroke::default() };
            let mut pb = PathBuilder::new();
            let mut x = -H;
            while x < W {
                pb.move_to(x, H);
                pb.line_to(x + H, 0.0);
                x += 22.0;
            }
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &solid(hex("#26262D", 1.0)), &st, t, None);
            }
        }
        Preset::Sand => fill_linear(pm, false, &[(0.0, "#F1E3C8"), (1.0, "#D9BF94")], t),
        Preset::Paper => {
            pm.fill_rect(r, &solid(hex("#F1E8D8", 1.0)), t, None);
            let mut rng = Rng::new(9);
            for _ in 0..300 {
                let (x, y, rr) = (rng.unit() * W, rng.unit() * H, 0.8 + rng.unit() * 1.6);
                pm.fill_path(&circle(x, y, rr), &solid(hex("#C9B89A", 0.25)), FillRule::Winding, t, None);
            }
        }
        Preset::Rose => fill_linear(pm, true, &[(0.0, "#FFD9E2"), (1.0, "#F59BB4")], t),
        Preset::Sky => fill_linear(pm, false, &[(0.0, "#CFE9FF"), (1.0, "#7FB8F0")], t),
        Preset::Cinema => {
            pm.fill_rect(r, &solid(hex("#0B0A10", 1.0)), t, None);
            glow_at(pm, 360.0, 250.0, 380.0, "#E9C47A", 0.16, t);
            glow_at(pm, 120.0, 460.0, 260.0, "#6B3BFF", 0.12, t);
            let black = solid(hex("#000000", 1.0));
            pm.fill_rect(Rect::from_xywh(0.0, 0.0, W, 60.0).unwrap(), &black, t, None);
            pm.fill_rect(Rect::from_xywh(0.0, 480.0, W, 60.0).unwrap(), &black, t, None);
        }
        Preset::Tape => {
            pm.fill_rect(r, &solid(hex("#0B0E2A", 1.0)), t, None);
            glow_at(pm, 360.0, 270.0, 420.0, "#2B3BFF", 0.25, t);
            let line = solid(hex("#000000", 0.16));
            let mut y = 0.0;
            while y < H {
                pm.fill_rect(Rect::from_xywh(0.0, y, W, 1.2).unwrap(), &line, t, None);
                y += 4.0;
            }
        }
        Preset::Party => fill_linear(pm, true, &[(0.0, "#FF4F8B"), (0.55, "#FF8A3D"), (1.0, "#FFC93D")], t),
        _ => {}
    }
}

/// Однаковий у Rust і в TypeScript генератор випадкових чисел (mulberry32):
/// частинки анімацій стоять на тих самих місцях у перегляді й на диску.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed)
    }
    /// Число від 0 до 1.
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
    }
}

fn draw_picture(pm: &mut Pixmap, pic: &Pixmap, t: Transform) {
    let sx = W / pic.width() as f32;
    let sy = H / pic.height() as f32;
    let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
    pm.draw_pixmap(0, 0, pic.as_ref(), &paint, t.pre_scale(sx, sy), None);
}

fn scale_for(height: u32) -> Transform {
    Transform::from_scale(1.0, height as f32 / H)
}

fn item_face(it: &Item) -> &'static crate::fonts::Face {
    match &it.font_file {
        Some((file, index)) => crate::fonts::resolve(it.font, Some(file), *index).0,
        None => face(it.font),
    }
}

fn text_path(it: &Item, s: &str, x: f32) -> Option<Path> {
    item_face(it).path(it.size, it.spacing, x, it.baseline, s)
}

/// Підпис елемента (зі значком і другим підписом праворуч).
fn draw_label(pm: &mut Pixmap, it: &Item, paint: &Paint, t: Transform, thicken: f32) {
    let fill = |pm: &mut Pixmap, p: &Path| {
        pm.fill_path(p, paint, FillRule::Winding, t, None);
        if thicken > 0.0 {
            pm.stroke_path(p, paint, &Stroke { width: thicken, ..Stroke::default() }, t, None);
        }
    };
    let f = item_face(it);
    match it.icon {
        Icon::Play => fill(pm, &play_icon(it.text_x - it.size * 1.15, it.baseline, it.size)),
        Icon::Left => {
            let cy = it.baseline - f.cap * it.size / 2.0;
            pm.stroke_path(&arrow_icon(it.text_x - it.size * 1.02, cy, it.size, true), paint, &arrow_stroke(it.size + thicken * 4.0), t, None);
        }
        Icon::Right => {
            let cy = it.baseline - f.cap * it.size / 2.0;
            let x = it.text_x + f.width(it.size, it.spacing, &it.label) + it.size * 0.4;
            pm.stroke_path(&arrow_icon(x, cy, it.size, false), paint, &arrow_stroke(it.size + thicken * 4.0), t, None);
        }
        Icon::None => {}
    }
    if let Some(p) = text_path(it, &it.label, it.text_x) {
        fill(pm, &p);
    }
    if let Some((s, x)) = &it.right {
        if let Some(p) = text_path(it, s, *x) {
            fill(pm, &p);
        }
    }
}

/// Сам фон (готовий, свій колір чи фото) без затемнення й написів.
fn draw_base(pm: &mut Pixmap, bg: &Background, assets: &Assets, t: Transform) {
    let video = bg.video_path().and_then(|v| assets.video_frames.get(v));
    match video.or_else(|| bg.picture.as_ref().and_then(|p| assets.pictures.get(p))) {
        Some(p) => draw_picture(pm, p, t),
        None => match bg.color.as_deref().and_then(crate::layout::parse_hex) {
            Some(c) => {
                pm.fill_rect(full_rect(), &solid(color(c, 1.0)), t, None);
            }
            None => draw_preset(pm, bg.preset, t),
        },
    }
}

fn draw_dim(pm: &mut Pixmap, bg: &Background, t: Transform) {
    let dim = f32::from(bg.dim.min(80)) / 100.0;
    if dim > 0.0 {
        pm.fill_rect(full_rect(), &solid(color([0, 0, 0], dim)), t, None);
    }
}

/// Фон сторінки з усіма написами, кнопками (звичайними) і кадрами глав.
/// `height` — 540 для перегляду, 576 (PAL) чи 480 (NTSC) для диска.
pub fn render_background(page: &Page, assets: &Assets, height: u32) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, height).expect("кадр");
    let t = scale_for(height);
    draw_base(&mut pm, &page.bg, assets, t);
    draw_dim(&mut pm, &page.bg, t);
    draw_items(&mut pm, page, assets, height, t);
    pm
}

/// Лише фон 720×540 (без затемнення й написів) — основа рухомого меню.
pub fn render_base(page: &Page, assets: &Assets) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, H as u32).expect("кадр");
    draw_base(&mut pm, &page.bg, assets, Transform::identity());
    pm
}

/// Написи, кнопки й кадри на прозорому тлі 720×540 — вони лежать поверх рухомого фону.
pub fn render_overlay(page: &Page, assets: &Assets) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, H as u32).expect("кадр");
    draw_items(&mut pm, page, assets, H as u32, Transform::identity());
    pm
}

fn draw_items(pm: &mut Pixmap, page: &Page, assets: &Assets, height: u32, t: Transform) {
    for it in &page.items {
        match it.kind {
            ItemKind::Grid => {}
            ItemKind::Bar => {
                pm.fill_path(&rounded(it.x, it.y, it.w, it.h, it.h / 2.0), &solid(color(it.color, 1.0)), FillRule::Winding, t, None);
            }
            ItemKind::Thumb => {
                if let Some(th) = &it.thumb {
                    let r = th.rect;
                    if th.frame == Frame::Photo {
                        // Біла облямівка, як у фотокартки.
                        pm.fill_path(&rounded(r.x - 5.0, r.y - 5.0, r.w + 10.0, r.h + 10.0, 3.0), &solid(color(WHITE, 1.0)), FillRule::Winding, t, None);
                    }
                    let frame = frame_path(th.frame, r.x, r.y, r.w, r.h, 0.0);
                    let img = match &th.picture {
                        Some(p) => assets.pictures.get(p),
                        None => assets.thumbs.get(&thumb_key(th.video, th.at)),
                    };
                    match img {
                        Some(img) => {
                            let mut mask = Mask::new(W as u32, height).expect("маска");
                            mask.fill_path(&frame, FillRule::Winding, true, t);
                            let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..PixmapPaint::default() };
                            let tr = t.pre_translate(r.x, r.y).pre_scale(r.w / img.width() as f32, r.h / img.height() as f32);
                            pm.draw_pixmap(0, 0, img.as_ref(), &paint, tr, Some(&mask));
                        }
                        None => {
                            pm.fill_path(&frame, &solid(color([0x22, 0x24, 0x28], 1.0)), FillRule::Winding, t, None);
                        }
                    }
                }
                draw_label(pm, it, &solid(color(it.color, 1.0)), t, 0.0);
            }
            ItemKind::Text | ItemKind::Button => draw_label(pm, it, &solid(color(it.color, 1.0)), t, 0.0),
        }
    }
}

/// Шар підсвітки для spumux. DVD показує підсвітку лише 4 кольорами разом із прозорим:
/// прозорий, колір підсвітки `fill`, темний текст на плашці і один проміжний між ними.
/// `only` — малювати лише одну кнопку (для перегляду).
pub fn render_subpicture(page: &Page, look: Look, fill: [u8; 3], height: u32, only: Option<usize>) -> Pixmap {
    let t = scale_for(height);
    let w = W as u32;
    let new = || Pixmap::new(w, height).expect("кадр");
    let (mut plate, mut ink, mut ring, mut text) = (new(), new(), new(), new());
    let white = solid(color(WHITE, 1.0));
    for (b, &i) in page.buttons.iter().enumerate() {
        if only.is_some_and(|o| o != b) {
            continue;
        }
        let it = &page.items[i];
        match (it.kind, look) {
            (ItemKind::Thumb, _) => {
                if let Some(th) = &it.thumb {
                    let r = th.rect;
                    let st = Stroke { width: 4.0, ..Stroke::default() };
                    let grow = if th.frame == Frame::Photo { 10.0 } else { 5.0 };
                    ring.stroke_path(&frame_path(th.frame, r.x, r.y, r.w, r.h, grow), &white, &st, t, None);
                }
                draw_label(&mut text, it, &white, t, 0.9);
            }
            (_, Look::Plate) => {
                plate.fill_path(&rounded(it.x, it.y, it.w, it.h, it.h / 2.0), &white, FillRule::Winding, t, None);
                draw_label(&mut ink, it, &white, t, 0.0);
            }
            (_, Look::Outline) => {
                let st = Stroke { width: 3.0, ..Stroke::default() };
                ring.stroke_path(&rounded(it.x + 1.5, it.y + 1.5, it.w - 3.0, it.h - 3.0, (it.h - 3.0) / 2.0), &white, &st, t, None);
                draw_label(&mut text, it, &white, t, 0.9);
            }
            (_, Look::Text) => draw_label(&mut text, it, &white, t, 0.9),
        }
    }
    let mid = [
        ((u16::from(fill[0]) + u16::from(INK[0])) / 2) as u8,
        ((u16::from(fill[1]) + u16::from(INK[1])) / 2) as u8,
        ((u16::from(fill[2]) + u16::from(INK[2])) / 2) as u8,
    ];
    let mut out = new();
    let (pp, ip, rp, tp) = (plate.pixels(), ink.pixels(), ring.pixels(), text.pixels());
    for (i, px) in out.pixels_mut().iter_mut().enumerate() {
        let rgb = if pp[i].alpha() >= 128 {
            let ta = ip[i].alpha();
            Some(if ta >= 170 {
                INK
            } else if ta >= 70 {
                mid
            } else {
                fill
            })
        } else if rp[i].alpha() >= 110 || tp[i].alpha() >= 100 {
            Some(fill)
        } else {
            None
        };
        if let Some(c) = rgb {
            *px = tiny_skia::PremultipliedColorU8::from_rgba(c[0], c[1], c[2], 255).expect("колір");
        }
    }
    out
}

// ── Рух (етап 5) ─────────────────────────────────────────────
// Кожна анімація — функція від частки петлі `tt` (0…1), тож кінець петлі збігається з
// початком. Та сама математика є в src/lib/motion.ts для перегляду в редакторі.

/// Що рухати на сторінці й якими кольорами.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub anim: Anim,
    pub highlight: [u8; 3],
    /// Світлий готовий фон: частинки темніші.
    pub light: bool,
    /// Довжина петлі, секунди.
    pub secs: f32,
}

impl Motion {
    pub fn new(bg: &Background, highlight: [u8; 3]) -> Motion {
        let own = bg.video_path().is_some() || bg.picture.is_some() || bg.color.is_some();
        Motion { anim: bg.anim, highlight, light: !own && bg.preset.light(), secs: bg.loop_len() }
    }
}

/// Скільки разів частинка зі швидкістю `v` (пікселів за секунду) проходить кадр за петлю — ціле число.
fn laps(v: f32, secs: f32, span: f32) -> f32 {
    (v * secs / span).round().max(1.0)
}

const TAU: f32 = std::f32::consts::TAU;

fn wrap(v: f32, m: f32) -> f32 {
    v.rem_euclid(m)
}

/// Наближення фону для «Slow zoom».
pub fn zoom_scale(m: &Motion, tt: f32) -> f32 {
    if m.anim == Anim::Zoom {
        1.0 + 0.06 * (0.5 - 0.5 * (TAU * tt).cos())
    } else {
        1.0
    }
}

/// Анімація за написами (світло, пил, сніг, конфеті, лінії).
fn draw_behind(pm: &mut Pixmap, m: &Motion, tt: f32) {
    let t = Transform::identity();
    match m.anim {
        Anim::Light => {
            let cols: [[u8; 3]; 2] = [m.highlight, if m.light { [0xFF, 0xB3, 0x6B] } else { [0x3B, 0x6C, 0xFF] }];
            for (k, c) in cols.iter().enumerate() {
                let kf = k as f32;
                let ang = TAU * (tt + kf * 0.5);
                let cx = 470.0 - 120.0 * kf + 140.0 * ang.cos();
                let cy = 300.0 + 90.0 * (ang * if k == 0 { -1.0 } else { 1.0 }).sin();
                let a = if m.light { 0.3 } else { 0.35 };
                let g = radial(cx, cy, 260.0, &[(0.0, color(*c, a)), (1.0, color(*c, 0.0))]);
                pm.fill_rect(full_rect(), &shader_paint(g), t, None);
            }
        }
        Anim::Dust => {
            let c = if m.light { [0xC0, 0x8A, 0x3E] } else { WHITE };
            let a = if m.light { 0.75 } else { 0.6 };
            let mut rng = Rng::new(3);
            for _ in 0..50 {
                let (x0, y0, r, v, ph, tw0) = (rng.unit() * W, rng.unit() * H, 0.8 + rng.unit() * 2.2, 12.0 + rng.unit() * 24.0, rng.unit(), rng.unit());
                let y = wrap(y0 - tt * H * laps(v, m.secs, H), H);
                let x = x0 + 10.0 * (TAU * (2.0 * tt + ph)).sin();
                let tw = 0.5 + 0.5 * (TAU * (3.0 * tt + tw0)).sin();
                pm.fill_path(&circle(x, y, r), &solid(color(c, a * (0.3 + 0.7 * tw))), FillRule::Winding, t, None);
            }
        }
        Anim::Snow => {
            let c = if m.light { [0x9F, 0xB7, 0xD1] } else { WHITE };
            let mut rng = Rng::new(5);
            let span = H + 20.0;
            for _ in 0..80 {
                let (x0, y0, sz, v, ph) = (rng.unit() * W, rng.unit() * span, 2.0 + rng.unit() * 4.0, 30.0 + rng.unit() * 40.0, rng.unit());
                let y = wrap(y0 + tt * span * laps(v, m.secs, span), span) - 10.0;
                let x = x0 + 14.0 * (TAU * (2.0 * tt + ph)).sin();
                pm.fill_path(&circle(x, y, sz * 0.6), &solid(color(c, 0.85)), FillRule::Winding, t, None);
            }
        }
        Anim::Confetti => {
            const COLS: [[u8; 3]; 5] = [[0xFF, 0xFF, 0xFF], [0x4B, 0x2B, 0xFF], [0x1F, 0xD1, 0xB2], [0xFF, 0xF1, 0x5C], [0xFF, 0x4F, 0x8B]];
            let mut rng = Rng::new(7);
            let span = H + 20.0;
            for _ in 0..56 {
                let (x0, y0, sz, v, ph, ci, turns, a0) = (
                    rng.unit() * W,
                    rng.unit() * span,
                    2.5 + rng.unit() * 3.5,
                    40.0 + rng.unit() * 40.0,
                    rng.unit(),
                    rng.unit(),
                    1.0 + (rng.unit() * 3.0).floor(),
                    rng.unit(),
                );
                let y = wrap(y0 + tt * span * laps(v, m.secs, span), span) - 10.0;
                let x = x0 + 14.0 * (TAU * (2.0 * tt + ph)).sin();
                let ang = 360.0 * (turns * tt + a0);
                let c = COLS[((ci * 5.0) as usize).min(4)];
                if let Some(r) = Rect::from_xywh(-sz, -sz * 0.4, sz * 2.0, sz * 0.8) {
                    pm.fill_rect(r, &solid(color(c, 1.0)), Transform::from_rotate(ang).post_translate(x, y), None);
                }
            }
        }
        Anim::Lines => {
            let n = 7;
            for k in 0..n {
                let kf = k as f32;
                let ph = TAU * (tt + kf / n as f32);
                let mut pb = PathBuilder::new();
                let base = 330.0 + kf * 22.0;
                let mut xs = -20.0;
                pb.move_to(xs, base);
                while xs <= 760.0 {
                    let y = base + 28.0 * (xs / 120.0 + ph).sin() + 10.0 * (xs / 47.0 - ph * 2.0).sin();
                    pb.line_to(xs, y);
                    xs += 20.0;
                }
                if let Some(p) = pb.finish() {
                    let a = 0.4 * (1.0 - kf / n as f32 * 0.6);
                    pm.stroke_path(&p, &solid(color(m.highlight, a)), &Stroke { width: 1.6, ..Stroke::default() }, t, None);
                }
            }
        }
        _ => {}
    }
}

/// Анімація поверх написів (плівкове зерно). `idx` — номер кадру: зерно щоразу інше.
fn draw_front(pm: &mut Pixmap, m: &Motion, idx: u64) {
    if m.anim != Anim::Grain {
        return;
    }
    let t = Transform::identity();
    let mut rng = Rng::new((idx as u32).wrapping_mul(2_654_435_761).wrapping_add(11));
    for _ in 0..260 {
        let (x, y, white, a) = ((rng.unit() * (W - 2.0)).floor(), (rng.unit() * (H - 2.0)).floor(), rng.unit() < 0.5, 0.25 + rng.unit() * 0.4);
        if let Some(r) = Rect::from_xywh(x, y, 2.0, 2.0) {
            let mut p = solid(color(if white { WHITE } else { [0, 0, 0] }, a));
            p.anti_alias = false;
            pm.fill_rect(r, &p, t, None);
        }
    }
    let fl = 0.025 + 0.02 * (idx as f32 * 1.7).sin();
    pm.fill_rect(full_rect(), &solid(color(WHITE, fl)), t, None);
}

/// Один кадр рухомого меню 720×540: фон (з наближенням), затемнення, анімація, написи.
pub fn compose_frame(base: &Pixmap, overlay: &Pixmap, bg: &Background, m: &Motion, tt: f32, idx: u64) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, H as u32).expect("кадр");
    let z = zoom_scale(m, tt);
    let sx = W / base.width() as f32;
    let sy = H / base.height() as f32;
    let tr = Transform::from_translate(W / 2.0, H / 2.0).pre_scale(z, z).pre_translate(-W / 2.0, -H / 2.0).pre_scale(sx, sy);
    let paint = PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() };
    pm.draw_pixmap(0, 0, base.as_ref(), &paint, tr, None);
    draw_dim(&mut pm, bg, Transform::identity());
    draw_behind(&mut pm, m, tt);
    pm.draw_pixmap(0, 0, overlay.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    draw_front(&mut pm, m, idx);
    pm
}

/// Як сторінка виглядатиме на телевізорі з підсвіченою кнопкою (кадр 720×540).
pub fn render_preview(page: &Page, look: Look, highlight: [u8; 3], assets: &Assets, selected: Option<usize>, pressed: bool) -> Pixmap {
    let mut pm = if page.bg.moving() {
        let m = Motion::new(&page.bg, highlight);
        compose_frame(&render_base(page, assets), &render_overlay(page, assets), &page.bg, &m, 0.1, 0)
    } else {
        render_background(page, assets, H as u32)
    };
    if let Some(b) = selected.filter(|b| *b < page.buttons.len()) {
        let fill = if pressed { select_rgb(highlight) } else { highlight };
        let sub = render_subpicture(page, look, fill, H as u32, Some(b));
        pm.draw_pixmap(0, 0, sub.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    pm
}

/// PNG як `data:image/png;base64,…` — для показу в інтерфейсі.
pub fn png_data_url(p: &Pixmap) -> Result<String, String> {
    let png = p.encode_png().map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", base64(&png)))
}

pub fn base64(data: &[u8]) -> String {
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
