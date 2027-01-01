//! Меню диска DVDino (етап 4): кілька екранів із вільно розставленими написами й кнопками,
//! меню глав з кадрами, підсвітка кнопок і команди для dvdauthor.
//!
//! Тут лише чисті функції без запуску програм, тож усе можна перевірити тестами:
//! - [`model`] — задум людини з редактора ([`Doc`]);
//! - [`layout::expand`] — готові сторінки меню: що де стоїть, що робить кожна кнопка, куди ведуть стрілки;
//! - [`render`] — фон сторінки й шар підсвітки для spumux (не більше 4 кольорів, як вимагає DVD);
//! - [`author`] — описи для spumux і dvdauthor;
//! - [`check`] — перевірки перед записом.

pub mod author;
pub mod check;
pub mod fonts;
pub mod layout;
pub mod model;
pub mod render;

pub use author::{button_rect, dvdauthor_xml, spumux_xml, TitleRef};
pub use check::{check, Problem, ProblemKind};
pub use fonts::{installed_fonts, InstalledFont};
pub use layout::{expand, hms_short, nav, parse_hex, thumb_time, Item, ItemKind, Page, PageKind, Target, H, MAX_BUTTONS, MAX_SCREENS, SAFE, W};
pub use model::*;
pub use render::{base64, compose_frame, png_data_url, render_background, render_base, render_overlay, render_preview, render_subpicture, select_rgb, thumb_key, zoom_scale, Assets, Motion, Rng, INK, LIME, WHITE};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn el(id: &str, kind: Kind, text: &str, x: f32, y: f32, size: f32, action: Action) -> El {
        El {
            id: id.into(),
            kind,
            role: None,
            text: text.into(),
            x,
            y,
            size,
            font: if kind == Kind::Text { FontId::ManropeXbold } else { FontId::Manrope },
            color: "#FFFFFF".into(),
            align: Align::Left,
            action,
            icon: Icon::None,
            spacing: 0.0,
            font_file: None,
            font_index: 0,
            picture: false,
            picture_w: 0.0,
            frame: Frame::Rounded,
        }
    }

    fn role(id: &str, kind: Kind, r: Role, text: &str, x: f32, y: f32, size: f32) -> El {
        let mut e = el(id, kind, text, x, y, size, Action::None);
        e.role = Some(r);
        if r == Role::Back {
            e.icon = Icon::Left;
        }
        if r == Role::Next {
            e.icon = Icon::Right;
            e.align = Align::Right;
        }
        e
    }

    fn video(label: &str, minutes: usize) -> VideoRef {
        VideoRef {
            label: label.into(),
            path: String::new(),
            duration: minutes as f64 * 60.0,
            chapters: (0..minutes.div_ceil(5).max(1)).map(|i| Chapter { at: i as f64 * 300.0, name: String::new(), thumb_at: None, picture: None }).collect(),
            thumb_at: None,
            picture: None,
        }
    }

    fn doc() -> Doc {
        let mut play = el("pa", Kind::Button, "Play all", 72.0, 205.0, 26.0, Action::PlayAll);
        play.icon = Icon::Play;
        Doc {
            screens: vec![Screen {
                id: "main".into(),
                name: "Main menu".into(),
                bg: Background::default(),
                elements: vec![
                    el("t", Kind::Text, "Summer 2025", 72.0, 80.0, 54.0, Action::None),
                    el("bar", Kind::Bar, "", 72.0, 154.0, 44.0, Action::None),
                    play,
                    el("v1", Kind::Button, "Ichi The Killer", 72.0, 263.0, 26.0, Action::Play { video: 0 }),
                    el("v2", Kind::Button, "Holiday 2025", 72.0, 321.0, 26.0, Action::Play { video: 1 }),
                    el("ch", Kind::Button, "Chapters", 72.0, 379.0, 26.0, Action::Chapters { video: None }),
                ],
            }],
            chapters: ChapterTemplate {
                bg: Background::default(),
                elements: vec![
                    role("ct", Kind::Text, Role::Title, "", 72.0, 62.0, 40.0),
                    role("cs", Kind::Text, Role::Subtitle, "", 74.0, 112.0, 13.0),
                    role("cb", Kind::Button, Role::Back, "Main menu", 72.0, 446.0, 18.0),
                    role("cp", Kind::Button, Role::Prev, "Previous", 400.0, 446.0, 18.0),
                    role("cn", Kind::Button, Role::Next, "Next page", 648.0, 446.0, 18.0),
                ],
                grid: Rect { x: 72.0, y: 146.0, w: 576.0, h: 290.0 },
                per_page: 6,
                pictures: true,
                labels: LabelMode::Number,
                picker_title: "Chapters".into(),
                slots: Vec::new(),
                frame: Frame::Rounded,
                picker_pictures: false,
                picker_slots: Vec::new(),
                label_color: None,
            },
            chapter_menus: true,
            videos: vec![video("Ichi The Killer", 3), video("Holiday 2025", 31)],
            look: Look::Plate,
            highlight: "#AEFF00".into(),
            after: After::Menu,
        }
    }

    #[test]
    fn pages_in_disc_order() {
        let mut d = doc();
        // Одне відео з главами — меню вибору не потрібне, «Chapters» веде одразу в глави.
        let pages = expand(&d).unwrap();
        let keys: Vec<_> = pages.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["s:main", "c:1:0", "c:1:1"]);
        let main = &pages[0];
        assert_eq!(main.buttons.len(), 4);
        assert_eq!(main.button(0).target, Some(Target::PlayAll));
        assert_eq!(main.button(3).target, Some(Target::Page { page: 1 }));
        // Два відео з главами — є меню вибору.
        d.videos[0] = video("Ichi The Killer", 12);
        let pages = expand(&d).unwrap();
        let keys: Vec<_> = pages.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["s:main", "picker", "c:0:0", "c:1:0", "c:1:1"]);
        assert_eq!(pages[0].button(3).target, Some(Target::Page { page: 1 }));
        let picker = &pages[1];
        assert_eq!(picker.button(0).target, Some(Target::Page { page: 2 }));
        assert_eq!(picker.button(1).target, Some(Target::Page { page: 3 }));
        assert!(picker.items.iter().any(|i| i.label == "Chapters" && i.role == Some(Role::Title)));
        // Сторінка глав: 6 кнопок-кадрів, «далі», «назад», без «попередня» на першій сторінці.
        let c = &pages[3];
        assert_eq!(c.buttons.len(), 8);
        assert_eq!(c.button(0).target, Some(Target::Chapter { video: 1, chapter: 0 }));
        assert!(c.items.iter().any(|i| i.label == "CHAPTERS · PAGE 1 OF 2"));
        assert!(c.items.iter().any(|i| i.role == Some(Role::Next) && i.target == Some(Target::Page { page: 4 })));
        assert!(!c.items.iter().any(|i| i.role == Some(Role::Prev)));
        let last = &pages[4];
        assert_eq!(last.buttons.len(), 3, "1 chapter + prev + back");
        assert!(last.items.iter().any(|i| i.role == Some(Role::Prev) && i.target == Some(Target::Page { page: 3 })));
        assert!(last.items.iter().any(|i| i.role == Some(Role::Back) && i.target == Some(Target::Page { page: 0 })));
        // Без меню глав кнопка «Chapters» нікуди не веде.
        d.chapter_menus = false;
        let pages = expand(&d).unwrap();
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].button(3).target, None);
    }

    #[test]
    fn extra_screens_and_back() {
        let mut d = doc();
        d.screens[0].elements.push(el("x", Kind::Button, "Extras", 72.0, 430.0, 26.0, Action::Menu { screen: "extras".into() }));
        d.screens.push(Screen {
            id: "extras".into(),
            name: "Extras".into(),
            bg: Background { preset: Preset::Ocean, dim: 20, ..Background::default() },
            elements: vec![el("b", Kind::Button, "Back", 72.0, 400.0, 22.0, Action::Back)],
        });
        let pages = expand(&d).unwrap();
        assert_eq!(pages[1].key, "s:extras");
        assert_eq!(pages[0].button(4).target, Some(Target::Page { page: 1 }));
        assert_eq!(pages[1].button(0).target, Some(Target::Page { page: 0 }));
        // «Back» у головному меню нікуди не веде; неіснуючий екран — теж.
        d.screens[0].elements[5].action = Action::Back;
        d.screens[0].elements[6].action = Action::Menu { screen: "nope".into() };
        let pages = expand(&d).unwrap();
        assert_eq!(pages[0].button(3).target, None);
        assert_eq!(pages[0].button(4).target, None);
        let probs = check(&pages);
        assert_eq!(probs.iter().filter(|p| p.kind == ProblemKind::NoAction).count(), 2);
        assert!(probs.iter().all(|p| p.kind != ProblemKind::NoAction || p.blocks));
    }

    #[test]
    fn alignment_moves_the_box() {
        let mut e = el("a", Kind::Button, "Hello", 360.0, 200.0, 26.0, Action::PlayAll);
        let l = layout::place(&e, "Hello");
        e.align = Align::Center;
        let c = layout::place(&e, "Hello");
        e.align = Align::Right;
        let r = layout::place(&e, "Hello");
        assert_eq!(l.x, 360.0);
        assert!((c.x + c.w / 2.0 - 360.0).abs() < 0.01);
        assert!((r.x + r.w - 360.0).abs() < 0.01);
        assert!((l.h - 44.0).abs() < 0.01);
        assert!(l.text_x > l.x && l.baseline > l.y && l.baseline < l.y + l.h);
    }

    #[test]
    fn remote_arrows_follow_positions() {
        // Два стовпці по дві кнопки.
        let r = |x: f32, y: f32| Rect { x, y, w: 200.0, h: 44.0 };
        let n = nav(&[r(72.0, 200.0), r(72.0, 260.0), r(372.0, 200.0), r(372.0, 260.0)]);
        assert_eq!(n[0], [1, 1, 0, 2]); // вгору по колу — на нижню в стовпці
        assert_eq!(n[1], [0, 0, 1, 3]);
        assert_eq!(n[2][2], 0);
        assert_eq!(n[3][2], 1);
        // Одна кнопка — стрілки нікуди не ведуть.
        assert_eq!(nav(&[r(0.0, 0.0)]), vec![[0, 0, 0, 0]]);
    }

    #[test]
    fn chapter_grid_navigation_and_safe_area() {
        let pages = expand(&doc()).unwrap();
        let c = &pages[1];
        // 0 1 2 / 3 4 5, потім «назад» (6) і «далі» (7).
        assert_eq!(c.nav[0][3], 1);
        assert_eq!(c.nav[1][1], 4);
        assert_eq!(c.nav[2][3], 2, "no wrap to the right");
        let down = c.nav[3][1];
        assert!(c.button(down).role == Some(Role::Back), "{:?}", c.button(down).label);
        assert!(c.button(c.nav[5][1]).role == Some(Role::Next));
        let probs = check(&pages);
        assert!(probs.is_empty(), "{probs:?}");
    }

    #[test]
    fn subpicture_has_at_most_four_colors_for_every_look() {
        let mut d = doc();
        for look in [Look::Plate, Look::Outline, Look::Text] {
            d.look = look;
            let pages = expand(&d).unwrap();
            for p in &pages {
                for h in [576, 480] {
                    let s = render_subpicture(p, look, LIME, h, None);
                    let colors: HashSet<[u8; 4]> = s.pixels().iter().map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).collect();
                    assert!(colors.len() <= 4, "{look:?} {}: {} colors", p.key, colors.len());
                    assert!(colors.contains(&[0xAE, 0xFF, 0, 255]), "{look:?} {}", p.key);
                }
            }
        }
    }

    #[test]
    fn backgrounds_and_preview_render() {
        let mut d = doc();
        let pages = expand(&d).unwrap();
        let mut assets = Assets::default();
        let main = &pages[0];
        let bg = render_background(main, &assets, 576);
        assert_eq!((bg.width(), bg.height()), (720, 576));
        let b = main.button(1);
        let y = ((b.baseline - 6.0) * 576.0 / 540.0) as u32;
        let row: Vec<_> = (b.text_x as u32..(b.x + b.w) as u32).map(|x| bg.pixel(x, y).unwrap()).collect();
        assert!(row.iter().any(|p| p.red() > 230 && p.green() > 230), "no white text");
        let pv = render_preview(main, Look::Plate, LIME, &assets, Some(0), false);
        let p = pv.pixel((b.x + 4.0) as u32, (main.button(0).y + main.button(0).h / 2.0) as u32).unwrap();
        assert_eq!([p.red(), p.green(), p.blue()], [0xAE, 0xFF, 0]);
        // Кадр глави малюється в своєму місці.
        let c = &pages[1];
        let th = c.button(0).thumb.clone().unwrap();
        let mut red = tiny_skia::Pixmap::new(32, 24).unwrap();
        red.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        assets.thumbs.insert(thumb_key(th.video, th.at), red);
        let bg = render_background(c, &assets, 540);
        let px = bg.pixel((th.rect.x + th.rect.w / 2.0) as u32, (th.rect.y + th.rect.h / 2.0) as u32).unwrap();
        assert_eq!([px.red(), px.green(), px.blue()], [255, 0, 0]);
        // Фото з затемненням.
        let mut pic = tiny_skia::Pixmap::new(720, 540).unwrap();
        pic.fill(tiny_skia::Color::WHITE);
        assets.pictures.insert("p.jpg".into(), pic);
        d.screens[0].bg = Background { preset: Preset::Night, picture: Some("p.jpg".into()), dim: 50, ..Background::default() };
        let pages = expand(&d).unwrap();
        let bg = render_background(&pages[0], &assets, 480);
        let px = bg.pixel(700, 470).unwrap();
        assert!((120..=135).contains(&px.red()), "{}", px.red());
        assert_eq!(pages[0].needs().0, vec!["p.jpg".to_string()]);
        for preset in [Preset::Graphite, Preset::Ocean, Preset::Forest, Preset::Plum] {
            d.screens[0].bg = Background { preset, ..Background::default() };
            render_background(&expand(&d).unwrap()[0], &assets, 480);
        }
    }

    #[test]
    fn no_pictures_and_names_mode() {
        let mut d = doc();
        d.chapters.pictures = false;
        d.chapters.labels = LabelMode::Names;
        d.videos[1].chapters[2].name = "At the beach".into();
        let pages = expand(&d).unwrap();
        let c = &pages[1];
        assert_eq!(c.button(0).kind, ItemKind::Button);
        // З назвами — лише назва (без часу), щоб перемикач було видно одразу.
        assert_eq!(c.button(0).label, "Chapter 1");
        assert_eq!(c.button(2).label, "At the beach");
        assert!(check(&pages).is_empty(), "{:?}", check(&pages));
        d.chapters.per_page = 9;
        assert_eq!(expand(&d).unwrap().len(), 2, "7 chapters fit one page of 9");
    }

    #[test]
    fn own_chapter_places_pictures_frames_and_picker_pictures() {
        let mut d = doc();
        d.videos[0].chapters = vec![
            Chapter { at: 0.0, name: String::new(), thumb_at: None, picture: None },
            Chapter { at: 60.0, name: String::new(), thumb_at: Some(75.0), picture: None },
        ];
        d.videos[1].chapters[1].picture = Some("ch.jpg".into());
        d.videos[1].picture = Some("cover.jpg".into());
        d.chapters.picker_pictures = true;
        d.chapters.frame = Frame::Circle;
        d.chapters.slots = vec![None, Some(Rect { x: 300.0, y: 10.0, w: 200.0, h: 150.0 })];
        let pages = expand(&d).unwrap();
        // Меню вибору відео — кадри, у другого відео своя картинка.
        let picker = &pages[1];
        assert_eq!(picker.kind, PageKind::Picker);
        assert_eq!(picker.button(0).kind, ItemKind::Thumb);
        assert_eq!(picker.button(1).thumb.as_ref().unwrap().picture.as_deref(), Some("cover.jpg"));
        assert!(picker.needs().0.contains(&"cover.jpg".to_string()));
        // Свій момент кадру, свої місце й розмір другого кадру, вид рамки.
        let c = &pages[2];
        let t1 = c.button(1).thumb.clone().unwrap();
        assert_eq!(t1.at, 75.0);
        assert_eq!(t1.frame, Frame::Circle);
        assert_eq!((t1.rect.x, t1.rect.y, t1.rect.w, t1.rect.h), (d.chapters.grid.x + 300.0, d.chapters.grid.y + 10.0, 200.0, 150.0));
        assert_eq!(c.button(0).thumb.clone().unwrap().at, 2.0, "default frame is 2 s in");
        assert_eq!(c.button(1).el.as_deref(), Some("slot:1"));
        let h = &pages[3];
        assert!(h.needs().0.contains(&"ch.jpg".to_string()));
        // Підсвітка рамки малюється в межах 4 кольорів.
        let sp = render_subpicture(c, d.look, [0xAE, 0xFF, 0x00], 576, None);
        assert!(sp.pixels().iter().any(|p| p.alpha() > 0));
    }

    #[test]
    fn video_button_as_picture_and_old_oval_frame() {
        let mut d = doc();
        let mut b = el("pv", Kind::Button, "Holiday", 360.0, 200.0, 20.0, Action::Play { video: 1 });
        b.align = Align::Center;
        b.picture = true;
        b.picture_w = 200.0;
        b.frame = Frame::Photo;
        d.videos[1].picture = Some("cover.jpg".into());
        d.screens[0].elements.push(b);
        let pages = expand(&d).unwrap();
        let it = pages[0].items.iter().find(|i| i.el.as_deref() == Some("pv")).unwrap();
        assert_eq!(it.kind, ItemKind::Thumb);
        assert!(it.button.is_some(), "still a remote button");
        let th = it.thumb.clone().unwrap();
        assert_eq!((th.rect.x, th.rect.y, th.rect.w, th.rect.h), (260.0, 200.0, 200.0, 150.0));
        assert_eq!(th.frame, Frame::Photo);
        assert!(pages[0].needs().0.contains(&"cover.jpg".to_string()));
        // Підпис по центру під кадром.
        let lw = it.text_x - 260.0;
        assert!(lw > 0.0 && it.baseline > 350.0);
        // Кнопка без відео лишається текстовою.
        let mut t = el("t", Kind::Button, "Play all", 100.0, 100.0, 20.0, Action::PlayAll);
        t.picture = true;
        assert_eq!(layout::place(&t, "Play all").kind, ItemKind::Button);
        assert!(layout::picture_video(&d, &t).is_none());
        // Старі проєкти з «oval» відкриваються як коло.
        let f: Frame = serde_json::from_str("\"oval\"").unwrap();
        assert_eq!(f, Frame::Circle);
    }

    #[test]
    fn spumux_rects_are_even_and_named() {
        let pages = expand(&doc()).unwrap();
        for p in &pages {
            let x = spumux_xml(p, 576, "hl.png", "sel.png");
            assert!(x.contains("format=\"PAL\""));
            for b in 0..p.buttons.len() {
                let r = button_rect(p.button(b), 576);
                assert!(r.0 % 2 == 0 && r.1 % 2 == 0 && r.2 % 2 == 0 && r.3 % 2 == 0, "{r:?}");
                assert!(r.2 < 720 && r.3 < 576 && r.0 < r.2 && r.1 < r.3);
                assert!(x.contains(&format!("name=\"b{}\"", b + 1)));
            }
        }
    }

    fn titles(n: usize) -> Vec<TitleRef> {
        (1..=n).map(|i| TitleRef { file: format!("t{i:02}.mpg"), chapters: "0:00:00".into() }).collect()
    }

    #[test]
    fn dvdauthor_menus_and_commands() {
        let pages = expand(&doc()).unwrap();
        let vobs: Vec<String> = (0..pages.len()).map(|i| format!("menu{i}.mpg")).collect();
        let x = dvdauthor_xml("dvd", "pal", &vobs, &titles(2), &pages, After::Menu);
        assert!(x.contains("<fpc>jump titleset 1 menu;</fpc>"));
        assert!(x.contains("<pre>if (g3 eq 2) jump menu 2; if (g3 eq 3) jump menu 3; if (g2 ge 1024) button = g2;</pre>"));
        assert!(x.contains("<button name=\"b1\">g1 = 1; g2 = 1024; g3 = 1; jump title 1;</button>"));
        assert!(x.contains("<button name=\"b3\">g1 = 0; g2 = 3072; g3 = 1; jump title 2;</button>"));
        assert!(x.contains("<button name=\"b4\">g1 = 0; g2 = 0; g3 = 0; jump menu 2;</button>"));
        assert!(x.contains("<button name=\"b2\">g1 = 0; g2 = 2048; g3 = 2; jump title 2 chapter 2;</button>"));
        assert!(x.contains("<pre>g3 = 0; if (g2 ge 1024) button = g2;</pre>"));
        assert!(x.contains("<vob file=\"menu2.mpg\" pause=\"inf\" />"));
        assert!(x.contains("<post>if (g1 eq 1) jump title 2; call menu;</post>"));
        assert!(x.contains("<post>g1 = 0; call menu;</post>"));
        assert_eq!(x.matches("<pgc").count(), 3 + 2);
        let x = dvdauthor_xml("dvd", "ntsc", &vobs, &titles(2), &pages, After::Next);
        assert!(x.contains("<post>jump title 2;</post>"));
        assert!(x.contains("format=\"ntsc\" aspect=\"4:3\""));
    }

    #[test]
    fn doc_from_frontend_json() {
        let d: Doc = serde_json::from_str(
            r##"{"screens":[{"id":"main","name":"Main menu","bg":{"preset":"ocean","picture":null,"dim":0},
                "elements":[{"id":"a","kind":"button","text":"Літо","x":72,"y":200,"size":26,"font":"inter","color":"#FFFFFF",
                "align":"center","action":{"type":"play","video":0},"icon":"play","spacing":0},
                {"id":"b","kind":"button","text":"Глави","x":72,"y":260,"size":26,"action":{"type":"chapters","video":null}},
                {"id":"c","kind":"button","text":"Ще","x":72,"y":320,"size":26,"action":{"type":"menu","screen":"x"}}]}],
              "chapters":{"bg":{"preset":"night"},"elements":[{"id":"r","kind":"button","role":"back","text":"Back","x":72,"y":440,"size":18}],
                "grid":{"x":72,"y":146,"w":576,"h":290},"perPage":4,"pictures":false,"labels":"names","pickerTitle":"Chapters"},
              "chapterMenus":true,"videos":[{"label":"A","path":"a.mp4","duration":600,"chapters":[{"at":0},{"at":300,"name":"Two"}]}],
              "look":"outline","highlight":"#3DD9FF","after":"next"}"##,
        )
        .unwrap();
        assert_eq!(d.look, Look::Outline);
        assert_eq!(d.screens[0].elements[0].action, Action::Play { video: 0 });
        assert_eq!(d.screens[0].elements[1].action, Action::Chapters { video: None });
        assert_eq!(d.chapters.elements[0].role, Some(Role::Back));
        let pages = expand(&d).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].button(1).target, Some(Target::Page { page: 1 }));
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(render::base64(b""), "");
        assert_eq!(render::base64(b"f"), "Zg==");
        assert_eq!(render::base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn motion_loops_seamlessly() {
        // Кадр на початку петлі й кадр «після кінця» однакові — на диску немає стрибка.
        let mut d = doc();
        let pages = expand(&d).unwrap();
        let assets = Assets::default();
        for anim in [Anim::Zoom, Anim::Light, Anim::Dust, Anim::Snow, Anim::Confetti, Anim::Lines] {
            for secs in [5u8, 15, 30] {
                let mut page = pages[0].clone();
                page.bg.anim = anim;
                page.bg.loop_secs = secs;
                let m = Motion::new(&page.bg, LIME);
                let (base, over) = (render_base(&page, &assets), render_overlay(&page, &assets));
                let a = compose_frame(&base, &over, &page.bg, &m, 0.0, 0);
                let b = compose_frame(&base, &over, &page.bg, &m, 1.0, 0);
                let diff = a.data().iter().zip(b.data()).filter(|(x, y)| x.abs_diff(**y) > 3).count();
                assert!(diff < 40, "{anim:?} {secs}s: {diff} bytes differ between loop start and end");
                let mid = compose_frame(&base, &over, &page.bg, &m, 0.37, 0);
                assert_ne!(a.data(), mid.data(), "{anim:?} doesn't move");
            }
        }
        d.screens[0].bg.anim = Anim::Grain;
        assert!(expand(&d).unwrap()[0].bg.moving());
    }

    #[test]
    fn every_preset_draws() {
        let pages = expand(&doc()).unwrap();
        let all = [
            Preset::Night, Preset::Graphite, Preset::Ocean, Preset::Forest, Preset::Plum, Preset::Sunset, Preset::Aurora, Preset::Midnight,
            Preset::Ember, Preset::Dots, Preset::Stripes, Preset::Sand, Preset::Paper, Preset::Rose, Preset::Sky, Preset::Cinema,
            Preset::Tape, Preset::Party,
        ];
        let dump = std::env::var("DVDINO_DUMP").ok();
        for (i, p) in all.iter().enumerate() {
            let mut page = pages[0].clone();
            page.bg.preset = *p;
            page.bg.anim = [Anim::Light, Anim::Dust, Anim::Snow, Anim::Confetti, Anim::Grain, Anim::Lines][i % 6];
            let pm = render_preview(&page, Look::Plate, LIME, &Assets::default(), Some(1), false);
            let px = pm.pixel(5, 300).unwrap();
            assert_eq!(px.alpha(), 255, "{p:?} leaves the background transparent");
            if let Some(dir) = &dump {
                pm.save_png(format!("{dir}/preset-{i:02}.png")).unwrap();
            }
        }
    }

    #[test]
    fn old_background_json_still_reads() {
        // Збереження з етапу 4 без полів руху: меню нерухоме, петля 15 с.
        let bg: Background = serde_json::from_str(r#"{"preset":"ocean","picture":null,"dim":20}"#).unwrap();
        assert!(!bg.moving());
        assert_eq!(bg.loop_len(), 15.0);
        assert!(bg.smooth);
        let bg: Background = serde_json::from_str(r#"{"preset":"party","anim":"confetti","loopSecs":2}"#).unwrap();
        assert!(bg.moving());
        assert_eq!(bg.loop_len(), 5.0);
    }

    #[test]
    fn moving_menu_loops_in_dvdauthor() {
        let mut d = doc();
        d.screens[0].bg.anim = Anim::Snow;
        let pages = expand(&d).unwrap();
        let vobs: Vec<String> = (0..pages.len()).map(|i| format!("m{i}.mpg")).collect();
        let x = dvdauthor_xml("out", "pal", &vobs, &[], &pages, After::Menu);
        assert!(x.contains("<vob file=\"m0.mpg\" />\n        <post>jump cell 1;</post>"));
        // Меню глав лишилися нерухомими.
        assert!(x.contains("<vob file=\"m1.mpg\" pause=\"inf\" />"));
    }
}
