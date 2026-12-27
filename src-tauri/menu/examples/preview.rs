//! Малює меню в PNG для перегляду: `cargo run -p dvdino-menu --example preview -- <папка>`.
use dvdino_menu::*;

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut m = Menu {
        title: "Summer 2025".into(),
        play_all: true,
        play_all_label: "Play all".into(),
        items: vec!["Ichi The Killer".into(), "Holiday 2025".into(), "Phone clip vertical".into()],
        preset: Preset::Night,
        highlight: "#AEFF00".into(),
    };
    let save = |p: tiny_skia::Pixmap, name: &str| p.save_png(format!("{out}/{name}")).unwrap();
    let l = layout(&m).unwrap();
    save(render_preview(&m, &l, None, Some(0), false), "preview-night.png");
    save(render_background(&m, &l, None, 576), "disc-bg-pal.png");
    save(render_subpicture(&l, m.highlight_rgb(), 576, None), "disc-highlight-pal.png");
    m.preset = Preset::Ocean;
    m.highlight = "#FFC83D".into();
    m.title = "Літо в Карпатах".into();
    m.items = (1..=11).map(|i| format!("Відео {i}: прогулянка")).collect();
    let l = layout(&m).unwrap();
    save(render_preview(&m, &l, None, Some(3), false), "preview-ocean-many.png");
    std::fs::write(format!("{out}/spumux.xml"), spumux_xml(&l, 576, "hl.png", "sel.png")).unwrap();
}
