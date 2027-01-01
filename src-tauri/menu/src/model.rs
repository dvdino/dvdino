//! Що людина складає в редакторі меню (етап 4): кілька екранів з вільно розставленими
//! написами й кнопками, шаблон меню глав і загальний вигляд підсвітки.
//!
//! Усі координати — у логічному кадрі 720×540 з квадратними пікселями (див. [`crate::W`]).

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Night,
    Graphite,
    Ocean,
    Forest,
    Plum,
    // Етап 5: ще 10 готових фонів.
    Sunset,
    Aurora,
    Midnight,
    Ember,
    Dots,
    Stripes,
    Sand,
    Paper,
    Rose,
    Sky,
    // Фони, які приносять лише шаблони (у списку фонів їх немає).
    Cinema,
    Tape,
    Party,
}

impl Preset {
    /// Світлий фон: на ньому частинки анімацій темніші.
    pub fn light(self) -> bool {
        matches!(self, Preset::Sand | Preset::Paper | Preset::Rose | Preset::Sky)
    }
}

/// Рух у меню (етап 5): фон меню стає короткою петлею відео, написи й кнопки стоять на місці.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Anim {
    #[default]
    None,
    /// Фон повільно наближається й вертається.
    Zoom,
    /// Кольорові плями світла пливуть за написами.
    Light,
    /// Дрібні порошинки піднімаються й мерехтять.
    Dust,
    /// Падає сніг.
    Snow,
    /// Падає кольорове конфеті.
    Confetti,
    /// Плівкове зерно й легке мерехтіння (поверх усього).
    Grain,
    /// Тонкі хвилі внизу.
    Lines,
}

/// Що робити, коли відео закінчилося (не в режимі «Play all»).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum After {
    /// Повернутися в меню, на кнопку, з якої почали.
    #[default]
    Menu,
    /// Грати наступне відео; після останнього — у меню.
    Next,
}

/// Як виглядає кнопка, на якій стоїть пульт.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// Плашка кольору підсвітки з темним текстом.
    #[default]
    Plate,
    /// Рамка навколо кнопки, текст кольору підсвітки.
    Outline,
    /// Лише текст стає кольору підсвітки.
    Text,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Text,
    Button,
    /// Коротка смужка-прикраса (як під назвою меню). `size` — її ширина.
    Bar,
}

/// Значок перед чи після підпису кнопки.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Icon {
    #[default]
    None,
    /// Трикутник «▶» перед текстом.
    Play,
    /// Стрілка «←» перед текстом.
    Left,
    /// Стрілка «→» після тексту.
    Right,
}

/// Особливі елементи шаблону меню глав: їхній текст чи дію підставляє програма.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Назва відео (у меню вибору відео — назва цього меню).
    Title,
    /// «CHAPTERS · PAGE 1 OF 2».
    Subtitle,
    /// Кнопка назад у головне меню.
    Back,
    /// Наступна сторінка глав.
    Next,
    /// Попередня сторінка глав.
    Prev,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum FontId {
    #[default]
    ManropeXbold,
    Manrope,
    Inter,
    Serif,
    Mono,
}

/// Що робить кнопка.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    #[default]
    None,
    /// Грати всі відео підряд.
    PlayAll,
    /// Грати одне відео (номер з 0).
    Play { video: usize },
    /// Меню глав відео; `None` — меню вибору відео (або одразу глави, якщо відео з главами одне).
    Chapters { video: Option<usize> },
    /// Відкрити інший екран за його `id`.
    Menu { screen: String },
    /// Назад у головне меню.
    Back,
}

/// Напис, кнопка чи смужка на екрані.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct El {
    pub id: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub role: Option<Role>,
    #[serde(default)]
    pub text: String,
    /// Точка прив'язки: лівий край, середина чи правий край (залежить від `align`) і верх.
    pub x: f32,
    pub y: f32,
    /// Розмір шрифту в пікселях кадру 720×540 (для смужки — ширина).
    pub size: f32,
    #[serde(default)]
    pub font: FontId,
    #[serde(default = "white")]
    pub color: String,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub action: Action,
    #[serde(default)]
    pub icon: Icon,
    /// Додатковий проміжок між літерами, пікселі.
    #[serde(default)]
    pub spacing: f32,
    /// Свій шрифт: файл на диску (замість вбудованого `font`) і номер шрифту у файлі .ttc.
    #[serde(default)]
    pub font_file: Option<String>,
    #[serde(default)]
    pub font_index: u32,
    /// Кнопка відео як кадр-превʼю з підписом під ним (лише для кнопок «грати відео» чи
    /// «глави відео»); інакше — звичайна текстова кнопка.
    #[serde(default)]
    pub picture: bool,
    /// Ширина кадру-превʼю, пікселі (висота — 3/4 від неї); 0 — 180.
    #[serde(default)]
    pub picture_w: f32,
    /// Рамка кадру-превʼю.
    #[serde(default)]
    pub frame: Frame,
}

fn white() -> String {
    "#FFFFFF".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Background {
    #[serde(default)]
    pub preset: Preset,
    /// Своє фото (шлях на диску); якщо є — замість кольору.
    #[serde(default)]
    pub picture: Option<String>,
    /// Затемнення поверх фону, 0–80 %.
    #[serde(default)]
    pub dim: u8,
    /// Свій суцільний колір фону ("#RRGGBB") замість готового; фото важливіше.
    #[serde(default)]
    pub color: Option<String>,
    /// Своє відео як фон (шлях на диску); важливіше за фото й колір.
    #[serde(default)]
    pub video: Option<String>,
    /// З якої секунди відео брати відрізок для петлі.
    #[serde(default)]
    pub video_start: f64,
    /// Анімація поверх фону.
    #[serde(default)]
    pub anim: Anim,
    /// Довжина петлі, секунди (5–30).
    #[serde(default = "default_loop")]
    pub loop_secs: u8,
    /// Плавна петля: кінець відео перетікає в початок (лише для свого відео).
    #[serde(default = "yes")]
    pub smooth: bool,
    /// Звук зі свого відео в меню (інакше тиша).
    #[serde(default)]
    pub sound: bool,
}

impl Default for Background {
    fn default() -> Self {
        Background {
            preset: Preset::default(),
            picture: None,
            dim: 0,
            color: None,
            video: None,
            video_start: 0.0,
            anim: Anim::None,
            loop_secs: default_loop(),
            smooth: true,
            sound: false,
        }
    }
}

fn default_loop() -> u8 {
    15
}

fn yes() -> bool {
    true
}

impl Background {
    /// Меню рухається: є анімація або своє відео.
    pub fn moving(&self) -> bool {
        self.anim != Anim::None || self.video.as_deref().is_some_and(|v| !v.is_empty())
    }
    /// Довжина петлі в секундах, обмежена 5–30.
    pub fn loop_len(&self) -> f32 {
        f32::from(self.loop_secs.clamp(5, 30))
    }
    pub fn video_path(&self) -> Option<&str> {
        self.video.as_deref().filter(|v| !v.is_empty())
    }
}

/// Один екран меню (головне меню чи додаткове).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub bg: Background,
    pub elements: Vec<El>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LabelMode {
    /// «Chapter 3» і час.
    #[default]
    Number,
    /// Назва глави (якщо є) і час.
    Names,
}

/// Шаблон меню глав: одне розміщення для всіх відео.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChapterTemplate {
    #[serde(default)]
    pub bg: Background,
    /// Назва, підзаголовок, кнопки «назад» і сторінок, а також свої написи.
    pub elements: Vec<El>,
    /// Де стоїть сітка глав.
    pub grid: Rect,
    /// Скільки глав на сторінці: 4, 6 або 9.
    pub per_page: u8,
    /// Кадри з відео над підписами.
    pub pictures: bool,
    #[serde(default)]
    pub labels: LabelMode,
    /// Назва меню вибору відео.
    pub picker_title: String,
    /// Свої місця й розміри кадрів (за номером кадру на сторінці), відносно лівого верхнього
    /// кута сітки; `w` — ширина кадру, висота — 3/4 від неї. `None` — місце із сітки.
    #[serde(default)]
    pub slots: Vec<Option<Rect>>,
    /// Рамка кадрів.
    #[serde(default)]
    pub frame: Frame,
    /// Меню вибору відео: кадри з відео (а не рядки тексту).
    #[serde(default)]
    pub picker_pictures: bool,
    /// Свої місця кадрів у меню вибору відео (так само, як `slots`).
    #[serde(default)]
    pub picker_slots: Vec<Option<Rect>>,
    /// Колір підписів глав і відео ("#RRGGBB"); нема — білий (етап 5: шаблони на світлому фоні).
    #[serde(default)]
    pub label_color: Option<String>,
}

/// Вигляд рамки кадру глави чи відео.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Frame {
    #[default]
    Rounded,
    Square,
    /// Коло посередині кадру (у старих проєктах — «oval»).
    #[serde(alias = "oval")]
    Circle,
    /// Біла облямівка, як у фотокартки.
    Photo,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    /// Початок глави, секунди від початку відео.
    pub at: f64,
    #[serde(default)]
    pub name: String,
    /// Свій момент для кадру (секунди); інакше — 2 с після початку глави.
    #[serde(default)]
    pub thumb_at: Option<f64>,
    /// Своя картинка замість кадру з відео.
    #[serde(default)]
    pub picture: Option<String>,
}

/// Відео на диску, як його бачить меню.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VideoRef {
    pub label: String,
    /// Файл відео — звідси беруться кадри для меню глав.
    #[serde(default)]
    pub path: String,
    pub duration: f64,
    pub chapters: Vec<Chapter>,
    /// Кадр для меню вибору відео: свій момент або своя картинка.
    #[serde(default)]
    pub thumb_at: Option<f64>,
    #[serde(default)]
    pub picture: Option<String>,
}

/// Усе меню диска.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Doc {
    /// Екрани; перший — головне меню.
    pub screens: Vec<Screen>,
    pub chapters: ChapterTemplate,
    /// Робити меню глав для відео, у яких глав більше однієї.
    pub chapter_menus: bool,
    pub videos: Vec<VideoRef>,
    #[serde(default)]
    pub look: Look,
    /// Колір підсвітки, наприклад "#AEFF00".
    pub highlight: String,
    #[serde(default)]
    pub after: After,
}
