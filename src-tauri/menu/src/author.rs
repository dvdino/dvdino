//! Опис кнопок для spumux і всього диска для dvdauthor.
//!
//! Регістри плеєра:
//! - g1 = 1 — зараз грає «Play all»;
//! - g2 — кнопка, яку підсвітити після повернення в меню (номер × 1024);
//! - g3 — меню (номер сторінки з 1), у яке повернутися після відео.
//!
//! Відео закінчується командою `call menu` — це завжди перше меню (головне). Його `pre`
//! переходить у меню з g3, а там `pre` підсвічує кнопку з g2.

use crate::layout::{Item, Page, Target, H, W};
use crate::model::After;

/// Прямокутник кнопки в пікселях диска (парні координати — так надійніше для spumux).
pub fn button_rect(b: &Item, height: u32) -> (u32, u32, u32, u32) {
    let k = height as f32 / H;
    let even_down = |v: f32| ((v.floor().max(0.0) as u32) / 2) * 2;
    let even_up = |v: f32, max: u32| (v.ceil().max(0.0) as u32).div_ceil(2).saturating_mul(2).min(max - 2);
    let x0 = even_down(b.x - 1.0);
    let x1 = even_up(b.x + b.w + 1.0, W as u32).max(x0 + 2);
    let y0 = even_down(b.y * k - 1.0);
    let y1 = even_up((b.y + b.h) * k + 1.0, height).max(y0 + 2);
    (x0, y0, x1, y1)
}

fn bname(i: usize) -> String {
    format!("b{}", i + 1)
}

/// Опис кнопок сторінки для spumux: картинки підсвітки (`highlight`) і натискання (`select`).
pub fn spumux_xml(page: &Page, height: u32, highlight: &str, select: &str) -> String {
    let fmt = if height == 576 { "PAL" } else { "NTSC" };
    let mut x = format!(
        "<subpictures format=\"{fmt}\">\n  <stream>\n    <spu force=\"yes\" start=\"00:00:00.00\" highlight=\"{highlight}\" select=\"{select}\">\n"
    );
    for (b, nav) in page.nav.iter().enumerate() {
        let (x0, y0, x1, y1) = button_rect(page.button(b), height);
        x.push_str(&format!(
            "      <button name=\"{}\" x0=\"{x0}\" y0=\"{y0}\" x1=\"{x1}\" y1=\"{y1}\" up=\"{}\" down=\"{}\" left=\"{}\" right=\"{}\" />\n",
            bname(b),
            bname(nav[0]),
            bname(nav[1]),
            bname(nav[2]),
            bname(nav[3])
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

/// Команда кнопки `b` на сторінці `page` (номер з 0).
fn command(target: Option<&Target>, page: usize, b: usize) -> String {
    let back = format!("g2 = {}; g3 = {};", (b + 1) * 1024, page + 1);
    match target {
        Some(Target::PlayAll) => format!("g1 = 1; {back} jump title 1;"),
        Some(Target::Play { video }) => format!("g1 = 0; {back} jump title {};", video + 1),
        Some(Target::Chapter { video, chapter }) => format!("g1 = 0; {back} jump title {} chapter {};", video + 1, chapter + 1),
        Some(Target::Page { page: p }) => format!("g1 = 0; g2 = 0; g3 = 0; jump menu {};", p + 1),
        // Кнопка без дії лишає все як є (перевірка перед записом про неї попереджає).
        None => format!("g2 = {}; g3 = 0; jump menu {};", (b + 1) * 1024, page + 1),
    }
}

/// XML для dvdauthor: диск із меню. `vobs[i]` — готове відео меню сторінки `pages[i]`.
pub fn dvdauthor_xml(dest: &str, format: &str, vobs: &[String], titles: &[TitleRef], pages: &[Page], after: After) -> String {
    let n = titles.len();
    let mut x = format!("<dvdauthor dest=\"{}\">\n", xml_escape(dest));
    x.push_str("  <vmgm>\n    <fpc>jump titleset 1 menu;</fpc>\n  </vmgm>\n");
    x.push_str("  <titleset>\n    <menus>\n");
    x.push_str(&format!("      <video format=\"{format}\" aspect=\"4:3\" />\n      <audio format=\"ac3\" />\n"));
    for (pi, page) in pages.iter().enumerate() {
        let mut pre = String::new();
        if pi == 0 {
            for k in 2..=pages.len() {
                pre.push_str(&format!("if (g3 eq {k}) jump menu {k}; "));
            }
            pre.push_str("if (g2 ge 1024) button = g2;");
            x.push_str(&format!("      <pgc entry=\"root\">\n        <pre>{pre}</pre>\n"));
        } else {
            x.push_str("      <pgc>\n        <pre>g3 = 0; if (g2 ge 1024) button = g2;</pre>\n");
        }
        for b in 0..page.buttons.len() {
            x.push_str(&format!(
                "        <button name=\"{}\">{}</button>\n",
                bname(b),
                command(page.button(b).target.as_ref(), pi, b)
            ));
        }
        let vob = vobs.get(pi).map(String::as_str).unwrap_or("");
        if page.bg.moving() {
            // Рухоме меню — коротка петля: після кінця відео знову з першої клітинки,
            // підсвічена кнопка лишається та сама.
            x.push_str(&format!("        <vob file=\"{}\" />\n        <post>jump cell 1;</post>\n      </pgc>\n", xml_escape(vob)));
        } else {
            x.push_str(&format!("        <vob file=\"{}\" pause=\"inf\" />\n      </pgc>\n", xml_escape(vob)));
        }
    }
    x.push_str("    </menus>\n    <titles>\n");
    x.push_str(&format!("      <video format=\"{format}\" aspect=\"4:3\" />\n      <audio format=\"ac3\" />\n"));
    for (i, t) in titles.iter().enumerate() {
        let post = if i + 1 < n {
            match after {
                After::Next => format!("jump title {};", i + 2),
                After::Menu => format!("if (g1 eq 1) jump title {}; call menu;", i + 2),
            }
        } else {
            "g1 = 0; call menu;".to_string()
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
