//! Малювання сторінок меню: фон (з усіма написами й кадрами) і шар підсвітки для spumux.
//!
//! Малюємо в логічному кадрі 720×540 і лише розтягуємо по висоті під кадр диска
//! 720×576 (PAL) чи 720×480 (NTSC), тож на телевізорі пропорції правильні.

use crate::fonts::face;
use crate::layout::{Item, ItemKind, Page, H, W};
use crate::model::{Frame, Icon, Look, Preset};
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
        Frame::Oval => {
            let mut pb = PathBuilder::new();
            if let Some(r) = Rect::from_xywh(x, y, w.max(1.0), h.max(1.0)) {
                pb.push_oval(r);
            }
            pb.finish().unwrap_or_else(|| rounded(x, y, w, h, h / 2.0))
        }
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
        let st = Stroke { width: 2.0, ..Stroke::default() };
        for rad in [150.0, 60.0] {
            pm.stroke_path(&circle(610.0, 300.0, rad), &solid(hex("#AEFF00", 0.07)), &st, t, None);
        }
        let wide = Stroke { width: 30.0, ..Stroke::default() };
        pm.stroke_path(&circle(610.0, 300.0, 105.0), &solid(hex("#FFFFFF", 0.04)), &wide, t, None);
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

/// Фон сторінки з усіма написами, кнопками (звичайними) і кадрами глав.
/// `height` — 540 для перегляду, 576 (PAL) чи 480 (NTSC) для диска.
pub fn render_background(page: &Page, assets: &Assets, height: u32) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, height).expect("кадр");
    let t = scale_for(height);
    match page.bg.picture.as_ref().and_then(|p| assets.pictures.get(p)) {
        Some(p) => draw_picture(&mut pm, p, t),
        None => match page.bg.color.as_deref().and_then(crate::layout::parse_hex) {
            Some(c) => {
                pm.fill_rect(full_rect(), &solid(color(c, 1.0)), t, None);
            }
            None => draw_preset(&mut pm, page.bg.preset, t),
        },
    }
    let dim = f32::from(page.bg.dim.min(80)) / 100.0;
    if dim > 0.0 {
        pm.fill_rect(full_rect(), &solid(color([0, 0, 0], dim)), t, None);
    }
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
                draw_label(&mut pm, it, &solid(color(it.color, 1.0)), t, 0.0);
            }
            ItemKind::Text | ItemKind::Button => draw_label(&mut pm, it, &solid(color(it.color, 1.0)), t, 0.0),
        }
    }
    pm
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

/// Як сторінка виглядатиме на телевізорі з підсвіченою кнопкою (кадр 720×540).
pub fn render_preview(page: &Page, look: Look, highlight: [u8; 3], assets: &Assets, selected: Option<usize>, pressed: bool) -> Pixmap {
    let mut pm = render_background(page, assets, H as u32);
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

pub(crate) fn base64(data: &[u8]) -> String {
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
