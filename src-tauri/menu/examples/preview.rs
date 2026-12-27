//! Малює всі сторінки меню в PNG для перегляду:
//! `cargo run -p dvdino-menu --example preview -- <меню.json> <папка> [кадр.png]`.
//! Меню — той самий JSON, що надсилає програма (приклад: `examples/sample.json`).
//! Кадр (необов'язково) підставляється замість усіх кадрів глав.
use dvdino_menu::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let doc = args.next().unwrap_or_else(|| "examples/sample.json".into());
    let out = args.next().unwrap_or_else(|| ".".into());
    let frame = args.next();
    std::fs::create_dir_all(&out).unwrap();
    let doc: Doc = serde_json::from_str(&std::fs::read_to_string(&doc).unwrap()).unwrap();
    let pages = expand(&doc).unwrap();
    let mut assets = Assets::default();
    if let Some(f) = frame {
        let pm = tiny_skia::Pixmap::load_png(&f).unwrap();
        for p in &pages {
            for (v, at) in p.needs().1 {
                assets.thumbs.insert(thumb_key(v, at), pm.clone());
            }
        }
    }
    let hl = parse_hex(&doc.highlight).unwrap_or(LIME);
    for (i, p) in pages.iter().enumerate() {
        render_preview(p, doc.look, hl, &assets, Some(0), false).save_png(format!("{out}/page{i}-preview.png")).unwrap();
        render_subpicture(p, doc.look, hl, 576, None).save_png(format!("{out}/page{i}-highlight-pal.png")).unwrap();
        std::fs::write(format!("{out}/page{i}-spumux.xml"), spumux_xml(p, 576, "hl.png", "sel.png")).unwrap();
    }
    for p in check(&pages) {
        println!("problem: {p:?}");
    }
    println!("{} pages", pages.len());
}
