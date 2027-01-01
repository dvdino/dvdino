// Задум меню диска (етап 4): екрани з вільно розставленими написами й кнопками,
// шаблон меню глав і вигляд підсвітки. Rust-частина (крейт dvdino-menu) малює з цього
// сторінки меню й диск. Координати — у кадрі 720×540 (4:3, квадратні пікселі).
import type { AfterVideo, MenuPreset } from "./api";
import type { Anim } from "./motion";

export type FontId = "manropeXbold" | "manrope" | "inter" | "serif" | "mono";
export type ElKind = "text" | "button" | "bar";
export type Role = "title" | "subtitle" | "back" | "next" | "prev";
export type Icon = "none" | "play" | "left" | "right";
export type Align = "left" | "center" | "right";
export type Look = "plate" | "outline" | "text";
export type LabelMode = "number" | "names";

/** Що робить кнопка. Відео — за id у проєкті (номер підставляється перед відправкою в Rust). */
export type Act =
  | { type: "none" }
  | { type: "playAll" }
  | { type: "play"; video: string }
  | { type: "chapters"; video: string | null }
  | { type: "menu"; screen: string }
  | { type: "back" };

export type El = {
  id: string;
  kind: ElKind;
  role?: Role;
  text: string;
  /** Точка прив'язки (лівий край / середина / правий край, залежно від align) і верх. */
  x: number;
  y: number;
  /** Розмір шрифту; для смужки — ширина. */
  size: number;
  font: FontId;
  color: string;
  align: Align;
  action: Act;
  icon: Icon;
  spacing: number;
  /** Свій шрифт: файл (або встановлений у системі) замість вбудованого `font`. */
  fontFile?: string;
  fontIndex?: number;
  /** Назва свого шрифту для списку. */
  fontName?: string;
  /** Кнопка відео як кадр-превʼю з підписом під ним (для «Play video» і «Chapters of video»). */
  picture?: boolean;
  /** Ширина кадру-превʼю (висота — 3/4); 0 або нема — 180. */
  pictureW?: number;
  frame?: StoredFrame;
};

/** Фон: готовий (`preset`), свій суцільний колір (`color`), фото або своє відео (важливіше за все).
 * Етап 5: анімація поверх фону й петля рухомого меню. */
export type Bg = {
  preset: MenuPreset;
  picture: string | null;
  dim: number;
  color?: string | null;
  video?: string | null;
  /** З якої секунди відео брати відрізок. */
  videoStart?: number;
  /** Тривалість свого відео (для повзунка початку). */
  videoDuration?: number;
  anim?: Anim;
  /** Довжина петлі, 5–30 с. */
  loopSecs?: number;
  /** Кінець відео перетікає в початок. */
  smooth?: boolean;
  /** Звук зі свого відео. */
  sound?: boolean;
};

/** Меню рухається: анімація або своє відео. */
export const bgMoving = (b: Bg) => (!!b.anim && b.anim !== "none") || !!b.video;
export type Screen = { id: string; name: string; bg: Bg; elements: El[] };
export type GridRect = { x: number; y: number; w: number; h: number };
export type Frame = "rounded" | "square" | "circle" | "photo";
/** Як рамка лежить у збереженні: "oval" — зі старих збережень, малюється як коло. */
export type StoredFrame = Frame | "oval";
export type ChapterTpl = {
  bg: Bg;
  elements: El[];
  grid: GridRect;
  perPage: 4 | 6 | 9;
  pictures: boolean;
  labels: LabelMode;
  pickerTitle: string;
  /** Свої місця кадрів (за номером на сторінці), відносно лівого верхнього кута сітки. */
  slots?: (GridRect | null)[];
  frame?: StoredFrame;
  /** Меню вибору відео кадрами, а не рядками тексту. */
  pickerPictures?: boolean;
  /** Свої місця кадрів у меню вибору відео. */
  pickerSlots?: (GridRect | null)[];
  /** Колір підписів глав (етап 5, шаблони на світлому фоні); нема — білий. */
  labelColor?: string | null;
};

export type MenuDesign = {
  v: 1;
  screens: Screen[];
  chapters: ChapterTpl;
  chapterMenus: boolean;
  look: Look;
  highlight: string;
  /** Порядок вкладок після «Main menu»: "picker", "chapters", "s:<id>". */
  tabOrder?: string[];
  /** Напрямні на полотні (координати кадру 720×540). */
  guides?: { v: number[]; h: number[] };
  /** Останній вибраний шаблон (етап 5). */
  template?: string;
};

/** Те, що йде в Rust (тип Doc у src-tauri/menu/src/model.rs). */
export type RustAct =
  | { type: "none" }
  | { type: "playAll" }
  | { type: "play"; video: number }
  | { type: "chapters"; video: number | null }
  | { type: "menu"; screen: string }
  | { type: "back" };
export type RustEl = Omit<El, "action"> & { action: RustAct };
export type Doc = {
  screens: { id: string; name: string; bg: Bg; elements: RustEl[] }[];
  chapters: Omit<ChapterTpl, "elements"> & { elements: RustEl[] };
  chapterMenus: boolean;
  videos: {
    label: string;
    path: string;
    duration: number;
    chapters: { at: number; name: string; thumbAt: number | null; picture: string | null }[];
    thumbAt: number | null;
    picture: string | null;
  }[];
  look: Look;
  highlight: string;
  after: AfterVideo;
};

export const W = 720;
export const H = 540;
export const SAFE = { x: 72, y: 54, w: 576, h: 432 };
export const MAX_SCREENS = 8;
export const MAX_BUTTONS = 24;

export const FONTS: { id: FontId; name: string; css: string }[] = [
  { id: "manropeXbold", name: "Manrope Extra Bold", css: "800 1em Manrope" },
  { id: "manrope", name: "Manrope Bold", css: "700 1em Manrope" },
  { id: "inter", name: "Inter", css: "700 1em Inter" },
  { id: "serif", name: "Liberation Serif", css: "700 1em serif" },
  { id: "mono", name: "DejaVu Sans Mono", css: "700 1em monospace" },
];
export const TEXT_COLORS = ["#FFFFFF", "#ECE6D6", "#C9D2C0", "#AEFF00", "#E8B76A", "#5FD3B3"];

const rid = () => Math.random().toString(36).slice(2, 9);

export function newEl(kind: ElKind, over: Partial<El> = {}): El {
  return {
    id: rid(),
    kind,
    text: kind === "button" ? "Button" : kind === "text" ? "Text" : "",
    x: 72,
    y: 240,
    size: kind === "text" ? 22 : kind === "bar" ? 44 : 24,
    font: kind === "text" ? "manrope" : "manrope",
    color: "#FFFFFF",
    align: "left",
    action: { type: "none" },
    icon: "none",
    spacing: 0,
    ...over,
  };
}

// ── Глави ───────────────────────────────────────────────
const STEP = 300;

/** Кількість глав за замовчуванням (як default_chapters у src-tauri/src/dvd.rs). */
export function defaultChapterCount(sec: number) {
  if (sec <= 1) return 1;
  return Math.min(99, Math.floor((sec - 1) / STEP) + 1);
}

/** Початки глав за кількістю (як chapter_marks у src-tauri/src/dvd.rs). */
export function autoMarks(sec: number, count: number) {
  const n = Math.max(1, Math.min(99, Math.round(count)));
  const step = n === defaultChapterCount(sec) ? STEP : sec / n;
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const t = Math.floor(i * step);
    if (t === 0 || t < sec - 2) out.push(t);
  }
  return out;
}

/** Свої початки глав, приведені до ладу (як clean_marks у src-tauri/src/dvd.rs). */
export function cleanMarks(marks: number[], sec: number) {
  const v = marks.filter((t) => Number.isFinite(t) && t > 0 && t < sec - 2).sort((a, b) => a - b);
  const out = [0];
  for (const t of v) if (t - out[out.length - 1] >= 1 && out.length < 99) out.push(Math.round(t * 10) / 10);
  return out;
}

/** Свій кадр: момент із відео (секунди) або своя картинка (шлях). */
export type ThumbSrc = { at?: number; picture?: string };
export type VideoLike = {
  id: string;
  path: string;
  duration: number;
  chapters: number;
  marks?: number[];
  chapterNames?: string[];
  chapterThumbs?: (ThumbSrc | null)[];
  menuThumb?: ThumbSrc;
};

export function videoMarks(v: VideoLike) {
  return v.marks?.length ? cleanMarks(v.marks, v.duration) : autoMarks(v.duration, v.chapters);
}

// ── Меню за замовчуванням ───────────────────────────────
export const CHAPTER_DEFAULT: ChapterTpl = {
  bg: { preset: "night", picture: null, dim: 0 },
  elements: [
    { ...newEl("text"), id: "ch-title", role: "title", text: "", x: 72, y: 56, size: 40, font: "manropeXbold" },
    { ...newEl("text"), id: "ch-sub", role: "subtitle", text: "", x: 74, y: 116, size: 13, font: "manrope", color: "#C9D2C0", spacing: 2.6 },
    { ...newEl("button"), id: "ch-back", role: "back", text: "Main menu", x: 72, y: 446, size: 18, icon: "left" },
    { ...newEl("button"), id: "ch-prev", role: "prev", text: "Previous", x: 492, y: 446, size: 18, icon: "left", align: "right" },
    { ...newEl("button"), id: "ch-next", role: "next", text: "Next page", x: 648, y: 446, size: 18, icon: "right", align: "right" },
  ],
  grid: { x: 72, y: 146, w: 576, h: 290 },
  perPage: 6,
  pictures: true,
  labels: "number",
  pickerTitle: "Chapters",
};

/** Кнопки головного меню стовпцями, як у простому меню етапу 3. */
function stackButtons(els: El[]) {
  const n = els.length;
  const top = 205;
  const avail = 486 - top;
  const cols = n <= 5 ? 1 : n <= 10 ? 2 : 3;
  const rows = Math.ceil(n / cols);
  const s = Math.max(14, Math.min(26, rows > 1 ? (26 * avail) / ((rows - 1) * 58 + 44) : 26));
  const step = (58 * s) / 26;
  const colw = (576 + 24) / cols;
  els.forEach((e, i) => {
    e.x = Math.round(72 + Math.floor(i / rows) * colw);
    e.y = Math.round(top + (i % rows) * step);
    e.size = Math.round(s * 10) / 10;
  });
}

export type DefaultInput = {
  title: string;
  playAll: boolean;
  perVideo: boolean;
  preset: MenuPreset;
  picture: string | null;
  highlight: string;
  videos: { id: string; label: string; chapters: number }[];
};

export function defaultDesign(i: DefaultInput): MenuDesign {
  const buttons: El[] = [];
  if (i.playAll) buttons.push(newEl("button", { id: "play-all", text: "Play all", icon: "play", action: { type: "playAll" } }));
  if (i.perVideo)
    for (const v of i.videos.slice(0, 16)) buttons.push(newEl("button", { text: v.label, action: { type: "play", video: v.id } }));
  if (i.videos.some((v) => v.chapters > 1)) buttons.push(newEl("button", { id: "chapters", text: "Chapters", action: { type: "chapters", video: null } }));
  if (!buttons.length) buttons.push(newEl("button", { id: "play-all", text: "Play all", icon: "play", action: { type: "playAll" } }));
  stackButtons(buttons);
  return {
    v: 1,
    screens: [
      {
        id: "main",
        name: "Main menu",
        bg: { preset: i.preset, picture: i.picture, dim: i.picture ? 35 : 0 },
        elements: [
          newEl("text", { id: "title", text: i.title, x: 72, y: 74, size: 54, font: "manropeXbold" }),
          newEl("bar", { id: "bar", x: 72, y: 154, size: 44, color: i.highlight }),
          ...buttons,
        ],
      },
    ],
    chapters: structuredClone(CHAPTER_DEFAULT),
    chapterMenus: true,
    look: "plate",
    highlight: i.highlight,
  };
}

/** Новий порожній екран із назвою й кнопкою назад. */
export function newScreen(name: string, bg: Bg): Screen {
  return {
    id: rid(),
    name,
    bg: { ...bg },
    elements: [
      newEl("text", { text: name, x: 72, y: 74, size: 44, font: "manropeXbold" }),
      newEl("button", { text: "Back", x: 72, y: 430, size: 22, icon: "left", action: { type: "back" } }),
    ],
  };
}

// ── Для Rust ────────────────────────────────────────────
export function toDoc(d: MenuDesign, videos: (VideoLike & { label: string })[], after: AfterVideo): Doc {
  const idx = new Map(videos.map((v, i) => [v.id, i]));
  const act = (a: Act): RustAct => {
    switch (a.type) {
      case "play": {
        const i = idx.get(a.video);
        return i === undefined ? { type: "none" } : { type: "play", video: i };
      }
      case "chapters":
        if (a.video === null) return { type: "chapters", video: null };
        return idx.has(a.video) ? { type: "chapters", video: idx.get(a.video)! } : { type: "none" };
      default:
        return a;
    }
  };
  const el = (e: El): RustEl => ({ ...e, action: act(e.action) });
  return {
    screens: d.screens.map((s) => ({ ...s, elements: s.elements.map(el) })),
    chapters: { ...d.chapters, elements: d.chapters.elements.map(el) },
    chapterMenus: d.chapterMenus,
    videos: videos.map((v) => ({
      label: v.label,
      path: v.path,
      duration: v.duration,
      chapters: videoMarks(v).map((at, i) => ({
        at,
        name: v.chapterNames?.[i] ?? "",
        thumbAt: v.chapterThumbs?.[i]?.at ?? null,
        picture: v.chapterThumbs?.[i]?.picture ?? null,
      })),
      thumbAt: v.menuThumb?.at ?? null,
      picture: v.menuThumb?.picture ?? null,
    })),
    look: d.look,
    highlight: d.highlight,
    after,
  };
}

/** Відео, на які в головному меню немає кнопки «грати». */
export function videosWithoutButton<T extends { id: string }>(d: MenuDesign, videos: T[]): T[] {
  const has = new Set<string>();
  for (const s of d.screens) for (const e of s.elements) if (e.action.type === "play") has.add(e.action.video);
  return videos.filter((v) => !has.has(v.id));
}

/** Поточна сторінка редактора: ключ сторінки з Rust ("s:<id>", "picker", "c:<відео>:<сторінка>"). */
export const screenKey = (id: string) => `s:${id}`;

export const fmtTime = (t: number) => {
  const s = Math.max(0, Math.round(t));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const x = s % 60;
  return (h ? `${h}:${String(m).padStart(2, "0")}` : String(m)) + ":" + String(x).padStart(2, "0");
};

/** "1:02:03", "5:00" чи "300" → секунди; null — не зрозуміло. */
export function parseTime(s: string): number | null {
  const parts = s.trim().split(":").map((p) => p.trim());
  if (!parts.length || parts.some((p) => !/^\d+(\.\d+)?$/.test(p))) return null;
  return parts.reduce((a, p) => a * 60 + Number(p), 0);
}
