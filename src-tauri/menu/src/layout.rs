//! Із задуму людини ([`Doc`]) — готові сторінки меню ([`Page`]): що де намальовано,
//! які кнопки є, що кожна робить і куди ведуть стрілки пульта.
//!
//! Порядок сторінок = порядок меню на диску: спершу екрани (перший — головне меню),
//! потім меню вибору відео (якщо треба), потім сторінки глав кожного відео.

use crate::fonts::face;
use crate::model::*;
use serde::Serialize;
use std::collections::HashMap;

/// Ширина й висота логічного кадру (квадратні пікселі, 4:3).
pub const W: f32 = 720.0;
pub const H: f32 = 540.0;
/// Безпечна зона телевізора (10 % з кожного боку): усе важливе — всередині.
pub const SAFE: Rect = Rect { x: 72.0, y: 54.0, w: 576.0, h: 432.0 };
/// Скільки кнопок дозволяємо на одній сторінці (DVD дозволяє 36).
pub const MAX_BUTTONS: usize = 24;
/// Скільки додаткових екранів (крім головного).
pub const MAX_SCREENS: usize = 8;

/// Що станеться після натискання кнопки.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Target {
    PlayAll,
    Play { video: usize },
    /// Відео з певної глави (номери з 0).
    Chapter { video: usize, chapter: usize },
    /// Інша сторінка меню (номер у списку сторінок).
    Page { page: usize },
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Text,
    Button,
    Bar,
    /// Кнопка глави з кадром із відео.
    Thumb,
    /// Рамка сітки глав (нічого не малює; лише для редактора).
    Grid,
}

/// Кадр для кнопки глави.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Thumb {
    pub video: usize,
    /// Звідки взяти кадр, секунди (уже готовий момент: свій або 2 с після початку глави).
    pub at: f64,
    pub rect: Rect,
    pub frame: Frame,
    /// Своя картинка замість кадру з відео.
    pub picture: Option<String>,
}

/// Одна річ на сторінці.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Елемент задуму, з якого зроблено (для редактора). Для кнопок глав — `None`.
    pub el: Option<String>,
    pub role: Option<Role>,
    pub kind: ItemKind,
    /// Прямокутник елемента (для кнопки — плашка підсвітки).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    /// Номер кнопки на сторінці (з 0), якщо це кнопка.
    pub button: Option<usize>,
    pub target: Option<Target>,
    #[serde(skip)]
    pub font: FontId,
    /// Свій шрифт (файл і номер у файлі), якщо є.
    #[serde(skip)]
    pub font_file: Option<(String, u32)>,
    /// Свій шрифт не відкрився — показано Manrope (для попередження).
    pub missing_font: bool,
    #[serde(skip)]
    pub size: f32,
    #[serde(skip)]
    pub spacing: f32,
    #[serde(skip)]
    pub color: [u8; 3],
    #[serde(skip)]
    pub text_x: f32,
    #[serde(skip)]
    pub baseline: f32,
    #[serde(skip)]
    pub icon: Icon,
    /// Другий підпис праворуч (час глави).
    #[serde(skip)]
    pub right: Option<(String, f32)>,
    #[serde(skip)]
    pub thumb: Option<Thumb>,
}

impl Item {
    pub fn rect(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: self.w, h: self.h }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PageKind {
    Screen { screen: usize },
    Picker,
    Chapters { video: usize, page: usize, pages: usize },
}

/// Готова сторінка меню.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// "s:<id екрана>", "picker" або "c:<відео>:<сторінка>".
    pub key: String,
    pub name: String,
    pub kind: PageKind,
    #[serde(skip)]
    pub bg: Background,
    pub items: Vec<Item>,
    /// Номери елементів `items`, що є кнопками, у порядку кнопок.
    pub buttons: Vec<usize>,
    /// Для кожної кнопки: куди ведуть ↑ ↓ ← →.
    pub nav: Vec<[usize; 4]>,
}

impl Page {
    pub fn button(&self, b: usize) -> &Item {
        &self.items[self.buttons[b]]
    }
    /// Фото й кадри, які треба підготувати, щоб намалювати сторінку.
    /// Що треба підготувати, щоб намалювати сторінку: картинки (фон і свої картинки кадрів)
    /// і кадри з відео (номер відео, момент).
    pub fn needs(&self) -> (Vec<String>, Vec<(usize, f64)>) {
        let mut pics: Vec<String> = self.bg.picture.iter().cloned().collect();
        let mut thumbs = Vec::new();
        for t in self.items.iter().filter_map(|i| i.thumb.as_ref()) {
            match &t.picture {
                Some(p) => pics.push(p.clone()),
                None => thumbs.push((t.video, t.at)),
            }
        }
        (pics, thumbs)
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

pub fn hms_short(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    let (h, m, x) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{x:02}")
    } else {
        format!("{m}:{x:02}")
    }
}

/// Відступи кнопки: плашка 44·s/26 заввишки, поля 20·s/26 (як в етапі 3).
fn pad(size: f32) -> f32 {
    size * 20.0 / 26.0
}
fn plate_h(size: f32) -> f32 {
    size * 44.0 / 26.0
}
fn icon_w(icon: Icon, size: f32) -> f32 {
    match icon {
        Icon::None => 0.0,
        Icon::Play => size * 0.65 + size * 0.5,
        Icon::Left | Icon::Right => size * 0.62 + size * 0.4,
    }
}

/// Розставляє один елемент. `text` — що написати (для ролей його підставляє програма).
pub fn place(el: &El, text: &str) -> Item {
    let (f, missing_font) = crate::fonts::resolve(el.font, el.font_file.as_deref(), el.font_index);
    let size = el.size.clamp(6.0, 160.0);
    let color = parse_hex(&el.color).unwrap_or([255, 255, 255]);
    let spacing = el.spacing.clamp(0.0, 40.0);
    let text = if el.kind == Kind::Bar { String::new() } else { text.trim().to_string() };
    let tw = f.width(size, spacing, &text);
    let iw = icon_w(el.icon, size);
    let (w, h, inner, baseline_off) = match el.kind {
        Kind::Text => {
            let h = (f.ascent - f.descent) * size;
            (tw + iw, h, 0.0, f.ascent * size)
        }
        Kind::Button => {
            let h = plate_h(size);
            (tw + iw + 2.0 * pad(size), h, pad(size), h / 2.0 + f.cap * size / 2.0)
        }
        Kind::Bar => (el.size.clamp(4.0, W), 5.0, 0.0, 0.0),
    };
    let x = match el.align {
        Align::Left => el.x,
        Align::Center => el.x - w / 2.0,
        Align::Right => el.x - w,
    };
    let lead = if matches!(el.icon, Icon::Play | Icon::Left) { iw } else { 0.0 };
    Item {
        el: Some(el.id.clone()),
        role: el.role,
        kind: match el.kind {
            Kind::Text => ItemKind::Text,
            Kind::Button => ItemKind::Button,
            Kind::Bar => ItemKind::Bar,
        },
        x,
        y: el.y,
        w,
        h,
        label: text,
        button: None,
        target: None,
        font: el.font,
        font_file: el.font_file.clone().filter(|f| !f.is_empty()).map(|f| (f, el.font_index)),
        missing_font,
        size,
        spacing,
        color,
        text_x: x + inner + lead,
        baseline: el.y + baseline_off,
        icon: el.icon,
        right: None,
        thumb: None,
    }
}

struct Index {
    screens: HashMap<String, usize>,
    picker: Option<usize>,
    /// Перша сторінка глав кожного відео з главами.
    chapters: HashMap<usize, (usize, usize)>,
    count: usize,
}

fn per_page(t: &ChapterTemplate) -> usize {
    match t.per_page {
        0..=4 => 4,
        5..=6 => 6,
        _ => 9,
    }
}

fn index(doc: &Doc) -> Index {
    let mut screens = HashMap::new();
    for (i, s) in doc.screens.iter().enumerate() {
        screens.entry(s.id.clone()).or_insert(i);
    }
    let mut next = doc.screens.len();
    let with: Vec<usize> =
        if doc.chapter_menus { (0..doc.videos.len()).filter(|&v| doc.videos[v].chapters.len() >= 2).collect() } else { vec![] };
    let picker = (with.len() >= 2).then(|| {
        next += 1;
        next - 1
    });
    let per = per_page(&doc.chapters);
    let mut chapters = HashMap::new();
    for v in with {
        let pages = doc.videos[v].chapters.len().div_ceil(per);
        chapters.insert(v, (next, pages));
        next += pages;
    }
    Index { screens, picker, chapters, count: next }
}

fn resolve(doc: &Doc, ix: &Index, a: &Action, on_main: bool) -> Option<Target> {
    match a {
        Action::None => None,
        Action::PlayAll => (!doc.videos.is_empty()).then_some(Target::PlayAll),
        Action::Play { video } => (*video < doc.videos.len()).then_some(Target::Play { video: *video }),
        Action::Chapters { video: Some(v) } => ix.chapters.get(v).map(|(p, _)| Target::Page { page: *p }),
        Action::Chapters { video: None } => match ix.picker {
            Some(p) => Some(Target::Page { page: p }),
            None => ix.chapters.values().next().map(|(p, _)| Target::Page { page: *p }),
        },
        Action::Menu { screen } => ix.screens.get(screen).map(|p| Target::Page { page: *p }),
        Action::Back => (!on_main).then_some(Target::Page { page: 0 }),
    }
}

/// Сітка: `n` клітинок, розставлених у `rect` по `cols` у рядку; повертає (x, y, ширина, висота клітинки).
fn cells(rect: Rect, n: usize, cols: usize, rows: usize, cell_w: f32, cell_h: f32) -> Vec<(f32, f32)> {
    // Кадри тримаються купкою посередині рамки: проміжки не ширші за GAP_X / GAP_Y.
    const GAP_X: f32 = 28.0;
    const GAP_Y: f32 = 18.0;
    let gx = if cols > 1 { ((rect.w - cell_w * cols as f32) / (cols - 1) as f32).clamp(0.0, GAP_X) } else { 0.0 };
    let gy = if rows > 1 { ((rect.h - cell_h * rows as f32) / (rows - 1) as f32).clamp(0.0, GAP_Y) } else { 0.0 };
    let bw = cell_w * cols as f32 + gx * (cols - 1) as f32;
    let bh = cell_h * rows as f32 + gy * (rows - 1) as f32;
    let (x0, y0) = (rect.x + ((rect.w - bw) / 2.0).max(0.0), rect.y + ((rect.h - bh) / 2.0).max(0.0));
    (0..n)
        .map(|i| {
            let (r, c) = (i / cols, i % cols);
            (x0 + c as f32 * (cell_w + gx), y0 + r as f32 * (cell_h + gy))
        })
        .collect()
}

/// Кнопки-рядки тексту в сітці (глави без кадрів, меню вибору відео).
fn text_grid(rect: Rect, labels: &[String], targets: Vec<Target>, color: &str) -> Vec<Item> {
    let n = labels.len().max(1);
    let cols = if n > 6 { 2 } else { 1 };
    let rows = n.div_ceil(cols);
    let step = (rect.h / rows as f32).min(58.0);
    let size = (step * 26.0 / 58.0).clamp(12.0, 26.0);
    let colw = rect.w / cols as f32;
    let f = face(FontId::Manrope);
    labels
        .iter()
        .zip(targets)
        .enumerate()
        .map(|(i, (l, t))| {
            let (c, r) = (i / rows, i % rows);
            let label = f.fit(size, 0.0, l, colw - 2.0 * pad(size) - 12.0);
            let el = El {
                id: String::new(),
                kind: Kind::Button,
                role: None,
                text: label.clone(),
                x: rect.x + c as f32 * colw,
                y: rect.y + r as f32 * step,
                size,
                font: FontId::Manrope,
                font_file: None,
                font_index: 0,
                picture: false,
                picture_w: 0.0,
                frame: Frame::Rounded,
                color: color.into(),
                align: Align::Left,
                action: Action::None,
                icon: Icon::None,
                spacing: 0.0,
            };
            let mut it = place(&el, &label);
            it.el = None;
            it.target = Some(t);
            it
        })
        .collect()
}

/// Кнопки глав з кадрами.
/// Момент для кадру за замовчуванням: 2 с після початку глави (якщо відео досить довге).
pub fn thumb_time(at: f64, duration: f64) -> f64 {
    if duration > at + 4.0 {
        at + 2.0
    } else {
        at
    }
}

/// Одна кнопка з кадром: що показати і куди веде.
pub struct ThumbCell {
    pub video: usize,
    pub at: f64,
    pub picture: Option<String>,
    pub label: String,
    /// Підпис праворуч (час глави).
    pub right: Option<String>,
    pub target: Target,
}

/// Кнопки з кадрами в сітці (або на своїх місцях із `slots`).
fn thumb_grid(t: &ChapterTemplate, per: usize, cells_in: Vec<ThumbCell>, slots: &[Option<Rect>], id: &str) -> Vec<Item> {
    let rect = t.grid;
    let (cols, rows) = match per {
        4 => (2usize, 2usize),
        6 => (3, 2),
        _ => (3, 3),
    };
    let gx_min = 20.0;
    let max_w = (rect.w - gx_min * (cols - 1) as f32) / cols as f32;
    // Підпис під кадром займає ~1.75 розміру шрифту; шрифт залежить від ширини кадру.
    let label_size = |tw: f32| (tw / 144.0 * 16.0).clamp(11.0, 22.0);
    let mut tw = max_w;
    let mut th = tw * 0.75;
    let mut ls = label_size(tw);
    // Біла облямівка фотокартки виходить за кадр — рядкам потрібне більше місця.
    let photo = if t.frame == Frame::Photo { 12.0 } else { 0.0 };
    let gy_min = 12.0;
    let avail = (rect.h - gy_min * (rows - 1) as f32) / rows as f32 - photo;
    if th + ls * 1.75 > avail {
        // Підганяємо кадр під висоту.
        for _ in 0..4 {
            th = (avail - ls * 1.75).max(20.0);
            tw = th / 0.75;
            ls = label_size(tw);
        }
    }
    let cell_h = th + ls * 1.75 + photo;
    let f = face(FontId::Manrope);
    let (dw, dh, dls) = (tw, th, ls);
    cells(rect, cells_in.len(), cols, rows, tw, cell_h)
        .into_iter()
        .zip(cells_in)
        .enumerate()
        .map(|(k, ((gx, gy), c))| {
            // Своє місце кадру, якщо його пересунули чи змінили розмір у редакторі.
            let (x, y, tw, th, ls) = match slots.get(k).copied().flatten() {
                Some(r) if r.w >= 20.0 => (rect.x + r.x, rect.y + r.y, r.w, r.w * 0.75, label_size(r.w)),
                _ => (gx, gy, dw, dh, dls),
            };
            let tw_right = c.right.as_deref().map(|r| f.width(ls, 0.0, r) + 10.0).unwrap_or(0.0);
            let name = f.fit(ls, 0.0, &c.label, tw - tw_right);
            let baseline = y + th + ls * 1.45;
            let pad = if t.frame == Frame::Photo { 5.0 } else { 0.0 };
            // Без часу праворуч (лише назва) підпис стоїть по центру під кадром.
            let text_x = if c.right.is_some() { x } else { x + (tw - f.width(ls, 0.0, &name)).max(0.0) / 2.0 };
            Item {
                el: Some(format!("{id}:{k}")),
                role: None,
                kind: ItemKind::Thumb,
                x: x - 6.0 - pad,
                y: y - 6.0 - pad,
                w: tw + 12.0 + 2.0 * pad,
                h: th + ls * 1.75 + 8.0 + 2.0 * pad,
                label: name,
                button: None,
                target: Some(c.target),
                font: FontId::Manrope,
                font_file: None,
                missing_font: false,
                size: ls,
                spacing: 0.0,
                color: t.label_color.as_deref().and_then(parse_hex).unwrap_or([255, 255, 255]),
                text_x,
                baseline: baseline + pad,
                icon: Icon::None,
                right: c.right.map(|r| {
                    let w = f.width(ls, 0.0, &r);
                    (r, x + tw - w)
                }),
                thumb: Some(Thumb { video: c.video, at: c.at, rect: Rect { x, y, w: tw, h: th }, frame: t.frame, picture: c.picture }),
            }
        })
        .collect()
}

/// Відео, кадр якого показує кнопка, якщо вона кадр-превʼю (грати відео чи його глави).
pub fn picture_video(doc: &Doc, e: &El) -> Option<usize> {
    if e.kind != Kind::Button || !e.picture {
        return None;
    }
    let v = match e.action {
        Action::Play { video } => video,
        Action::Chapters { video: Some(v) } => v,
        _ => return None,
    };
    (v < doc.videos.len()).then_some(v)
}

/// Кнопка відео як кадр-превʼю: `x`/`align` — край чи середина кадру, `y` — верх кадру;
/// підпис кнопки шрифтом елемента стоїть по центру під кадром.
fn picture_button(e: &El, vr: &VideoRef, v: usize) -> Item {
    let mut it = place(e, &e.text);
    let tw = if e.picture_w >= 40.0 { e.picture_w.min(W) } else { 180.0 };
    let th = tw * 0.75;
    let x = match e.align {
        Align::Left => e.x,
        Align::Center => e.x - tw / 2.0,
        Align::Right => e.x - tw,
    };
    let y = e.y;
    let f = crate::fonts::resolve(e.font, e.font_file.as_deref(), e.font_index).0;
    let ls = it.size;
    let label = f.fit(ls, it.spacing, &it.label, tw + 40.0);
    let lw = f.width(ls, it.spacing, &label);
    let pad = if e.frame == Frame::Photo { 5.0 } else { 0.0 };
    let below = if label.is_empty() { 0.0 } else { ls * 1.75 };
    it.kind = ItemKind::Thumb;
    it.icon = Icon::None;
    it.x = x - 6.0 - pad;
    it.y = y - 6.0 - pad;
    it.w = tw + 12.0 + 2.0 * pad;
    it.h = th + below + 8.0 + 2.0 * pad;
    it.text_x = x + (tw - lw) / 2.0;
    it.baseline = y + th + pad + ls * 1.45;
    it.label = label;
    it.thumb = Some(Thumb {
        video: v,
        at: vr.thumb_at.unwrap_or_else(|| thumb_time(vr.duration * 0.1, vr.duration)),
        rect: Rect { x, y, w: tw, h: th },
        frame: e.frame,
        picture: vr.picture.clone().filter(|p| !p.is_empty()),
    });
    it
}

fn grid_item(rect: Rect) -> Item {
    Item {
        el: Some("grid".into()),
        role: None,
        kind: ItemKind::Grid,
        x: rect.x,
        y: rect.y,
        w: rect.w,
        h: rect.h,
        label: String::new(),
        button: None,
        target: None,
        font: FontId::Manrope,
                font_file: None,
                missing_font: false,
        size: 0.0,
        spacing: 0.0,
        color: [255, 255, 255],
        text_x: 0.0,
        baseline: 0.0,
        icon: Icon::None,
        right: None,
        thumb: None,
    }
}

/// Перетворює задум на сторінки меню.
pub fn expand(doc: &Doc) -> Result<Vec<Page>, String> {
    if doc.screens.is_empty() {
        return Err("The menu has no screens".into());
    }
    let ix = index(doc);
    let mut pages = Vec::with_capacity(ix.count);
    for (si, s) in doc.screens.iter().enumerate() {
        let items = s
            .elements
            .iter()
            .map(|e| {
                let mut it = match picture_video(doc, e) {
                    Some(v) => picture_button(e, &doc.videos[v], v),
                    None => place(e, &e.text),
                };
                if e.kind == Kind::Button {
                    it.target = resolve(doc, &ix, &e.action, si == 0);
                }
                it
            })
            .collect();
        pages.push(finish(format!("s:{}", s.id), s.name.clone(), PageKind::Screen { screen: si }, s.bg.clone(), items));
    }
    let t = &doc.chapters;
    let template = |title: &str, subtitle: &str, prev: Option<usize>, next: Option<usize>| -> Vec<Item> {
        let mut out = Vec::new();
        for e in &t.elements {
            let it = match e.role {
                Some(Role::Title) => place(e, title),
                Some(Role::Subtitle) => place(e, subtitle),
                Some(Role::Back) => {
                    let mut it = place(e, &e.text);
                    it.target = Some(Target::Page { page: 0 });
                    it
                }
                Some(Role::Next) => match next {
                    Some(p) => {
                        let mut it = place(e, &e.text);
                        it.target = Some(Target::Page { page: p });
                        it
                    }
                    None => continue,
                },
                Some(Role::Prev) => match prev {
                    Some(p) => {
                        let mut it = place(e, &e.text);
                        it.target = Some(Target::Page { page: p });
                        it
                    }
                    None => continue,
                },
                None => {
                    let mut it = place(e, &e.text);
                    if e.kind == Kind::Button {
                        it.target = resolve(doc, &ix, &e.action, false);
                    }
                    it
                }
            };
            out.push(it);
        }
        out
    };
    if let Some(_p) = ix.picker {
        let mut vids: Vec<usize> = ix.chapters.keys().copied().collect();
        vids.sort_unstable();
        let mut items = if t.picker_pictures {
            let cells = vids
                .iter()
                .map(|&v| {
                    let vr = &doc.videos[v];
                    ThumbCell {
                        video: v,
                        at: vr.thumb_at.unwrap_or_else(|| thumb_time(vr.duration * 0.1, vr.duration)),
                        picture: vr.picture.clone().filter(|p| !p.is_empty()),
                        label: vr.label.clone(),
                        right: None,
                        target: Target::Page { page: ix.chapters[&v].0 },
                    }
                })
                .collect();
            thumb_grid(t, vids.len().clamp(4, 9), cells, &t.picker_slots, "pslot")
        } else {
            let labels: Vec<String> = vids.iter().map(|v| doc.videos[*v].label.clone()).collect();
            let targets = vids.iter().map(|v| Target::Page { page: ix.chapters[v].0 }).collect();
            text_grid(t.grid, &labels, targets, t.label_color.as_deref().unwrap_or("#FFFFFF"))
        };
        items.push(grid_item(t.grid));
        items.extend(template(&t.picker_title, "CHOOSE A VIDEO", None, None));
        pages.push(finish("picker".into(), t.picker_title.clone(), PageKind::Picker, t.bg.clone(), items));
    }
    let per = per_page(t);
    let mut vids: Vec<usize> = ix.chapters.keys().copied().collect();
    vids.sort_unstable();
    for v in vids {
        let (first, count) = ix.chapters[&v];
        let video = &doc.videos[v];
        for p in 0..count {
            let slice: Vec<(usize, &Chapter)> = video.chapters.iter().enumerate().skip(p * per).take(per).collect();
            let mut items = if t.pictures {
                let cells = slice
                    .iter()
                    .map(|(i, c)| {
                        let named = t.labels == LabelMode::Names && !c.name.trim().is_empty();
                        ThumbCell {
                            video: v,
                            at: c.thumb_at.unwrap_or_else(|| thumb_time(c.at, video.duration)),
                            picture: c.picture.clone().filter(|p| !p.is_empty()),
                            label: if named { c.name.trim().to_string() } else { format!("Chapter {}", i + 1) },
                            // Із назвами — лише назва, без часу; інакше номер і час.
                            right: (t.labels == LabelMode::Number).then(|| hms_short(c.at)),
                            target: Target::Chapter { video: v, chapter: *i },
                        }
                    })
                    .collect();
                thumb_grid(t, per, cells, &t.slots, "slot")
            } else {
                let labels: Vec<String> = slice
                    .iter()
                    .map(|(i, c)| match t.labels {
                        LabelMode::Names if !c.name.trim().is_empty() => c.name.trim().to_string(),
                        LabelMode::Names => format!("Chapter {}", i + 1),
                        _ => format!("Chapter {} · {}", i + 1, hms_short(c.at)),
                    })
                    .collect();
                let targets = slice.iter().map(|(i, _)| Target::Chapter { video: v, chapter: *i }).collect();
                text_grid(t.grid, &labels, targets, t.label_color.as_deref().unwrap_or("#FFFFFF"))
            };
            items.push(grid_item(t.grid));
            let subtitle = if count > 1 { format!("CHAPTERS · PAGE {} OF {count}", p + 1) } else { "CHAPTERS".into() };
            let prev = (p > 0).then(|| first + p - 1);
            let next = (p + 1 < count).then(|| first + p + 1);
            items.extend(template(&video.label, &subtitle, prev, next));
            let name = if count > 1 { format!("{} · {}/{count}", video.label, p + 1) } else { video.label.clone() };
            pages.push(finish(format!("c:{v}:{p}"), name, PageKind::Chapters { video: v, page: p, pages: count }, t.bg.clone(), items));
        }
    }
    Ok(pages)
}

fn finish(key: String, name: String, kind: PageKind, bg: Background, mut items: Vec<Item>) -> Page {
    let mut buttons = Vec::new();
    for (i, it) in items.iter_mut().enumerate() {
        if matches!(it.kind, ItemKind::Button | ItemKind::Thumb) {
            it.button = Some(buttons.len());
            buttons.push(i);
        }
    }
    let rects: Vec<Rect> = buttons.iter().map(|&i| items[i].rect()).collect();
    let nav = nav(&rects);
    Page { key, name, kind, bg, items, buttons, nav }
}

/// Куди ведуть стрілки пульта: до найближчої кнопки в тому напрямку. Угору й униз — по колу.
pub fn nav(r: &[Rect]) -> Vec<[usize; 4]> {
    let n = r.len();
    let c = |i: usize| (r[i].x + r[i].w / 2.0, r[i].y + r[i].h / 2.0);
    // Проміжок між відрізками [a0,a1] і [b0,b1] (0, якщо перетинаються).
    let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
    (0..n)
        .map(|i| {
            let (cx, cy) = c(i);
            let a = r[i];
            let mut out = [i; 4];
            for (d, slot) in out.iter_mut().enumerate() {
                let mut best: Option<(f32, usize)> = None;
                for j in (0..n).filter(|&j| j != i) {
                    let (jx, jy) = c(j);
                    let b = r[j];
                    let (ok, main, side) = match d {
                        0 => (jy < cy - 2.0, (a.y - (b.y + b.h)).max(0.0), gap(a.x, a.x + a.w, b.x, b.x + b.w)),
                        1 => (jy > cy + 2.0, (b.y - (a.y + a.h)).max(0.0), gap(a.x, a.x + a.w, b.x, b.x + b.w)),
                        2 => (jx < a.x, (a.x - (b.x + b.w)).max(0.0), gap(a.y, a.y + a.h, b.y, b.y + b.h)),
                        _ => (jx > a.x + a.w, (b.x - (a.x + a.w)).max(0.0), gap(a.y, a.y + a.h, b.y, b.y + b.h)),
                    };
                    // Убік — лише до кнопок, що справді стоять збоку, приблизно на тій самій висоті
                    // (а не до ширшої кнопки під нею).
                    if !ok || (d >= 2 && side > 0.5 * a.h.max(b.h)) {
                        continue;
                    }
                    let score = main + 3.0 * side + 0.01 * ((jx - cx).abs() + (jy - cy).abs());
                    if best.map_or(true, |(s, _)| score < s) {
                        best = Some((score, j));
                    }
                }
                if let Some((_, j)) = best {
                    *slot = j;
                } else if d < 2 && n > 1 {
                    // По колу: найдальша кнопка з протилежного боку, найближча по горизонталі.
                    let mut w: Option<(f32, f32, usize)> = None;
                    for j in (0..n).filter(|&j| j != i) {
                        let (jx, jy) = c(j);
                        let far = if d == 0 { jy } else { -jy };
                        let side = (jx - cx).abs();
                        if w.map_or(true, |(f, s, _)| far > f + 2.0 || ((far - f).abs() <= 2.0 && side < s)) {
                            w = Some((far, side, j));
                        }
                    }
                    if let Some((_, _, j)) = w {
                        *slot = j;
                    }
                }
            }
            out
        })
        .collect()
}
