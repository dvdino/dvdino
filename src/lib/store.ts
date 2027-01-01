// Стан проєкту й збірки. Один простий сховок на всю програму: сторінки читають його через
// useStore і змінюють через update. Проєкт зберігається між запусками (localStorage).
import type { ThumbSrc } from "./menuDesign";
import { useSyncExternalStore } from "react";
import type { AfterVideo, DiscType, Done, Drive, MenuPreset, MenuRequest, Mode, Plan, Progress, Quality, Standard, VideoInfo } from "./api";
import { t } from "../i18n";
import { defaultDesign, toDoc, type MenuDesign } from "./menuDesign";

export type Video = {
  id: string;
  path: string;
  name: string;
  duration: number;
  chapters: number;
  defaultChapters: number;
  hasAudio: boolean;
  thumb: string | null;
  /** Підпис кнопки в меню, якщо його змінили (інакше — імʼя файлу без розширення). */
  label?: string;
  /** Свої початки глав (секунди), якщо їх змінили в редакторі меню. */
  marks?: number[];
  /** Назви глав (за номером), для меню глав. */
  chapterNames?: string[];
  /** Свої кадри глав (за номером): момент із відео або своя картинка. */
  chapterThumbs?: (ThumbSrc | null)[];
  /** Кадр цього відео в меню вибору відео. */
  menuThumb?: ThumbSrc;
  /** Поки файл читається. */
  loading?: boolean;
  error?: string;
};

export type BuildStatus = "idle" | "running" | "done";

export type State = {
  name: string;
  videos: Video[];
  disc: DiscType;
  standard: Standard;
  quality: Quality;
  mode: Mode;
  verify: boolean;
  alsoIso: boolean;
  isoPath: string;
  folderPath: string;
  driveId: string | null;
  // Меню диска.
  menuOn: boolean;
  /** Задум меню з редактора (етап 4); null — ще не створено, буде зроблено з полів етапу 3. */
  menuDesign: MenuDesign | null;
  // Поля простого меню етапу 3 — лише щоб перенести старі проєкти в новий редактор.
  /** null — така сама, як назва проєкту. */
  menuTitle: string | null;
  menuPlayAll: boolean;
  menuPerVideo: boolean;
  menuPreset: MenuPreset;
  menuPicture: string | null;
  menuHighlight: string;
  menuAfter: AfterVideo;
  // Нижче — не зберігається.
  /** Що показали перевірки меню востаннє: скільки сторінок і чи щось не дає записати диск. */
  menuStatus: { pages: number; blocking: string | null; movingSecs?: number } | null;
  plan: Plan | null;
  drives: Drive[] | null;
  drivesBusy: boolean;
  build: BuildStatus;
  progress: Progress | null;
  done: Done | null;
  log: string[];
};

const KEY = "dvdino.project.v1";
const SAVED: (keyof State)[] = [
  "name", "videos", "disc", "standard", "quality", "mode", "verify", "alsoIso", "isoPath", "folderPath", "driveId",
  "menuOn", "menuDesign", "menuTitle", "menuPlayAll", "menuPerVideo", "menuPreset", "menuPicture", "menuHighlight", "menuAfter",
];

function initial(): State {
  const base: State = {
    name: "",
    videos: [],
    disc: "DVD-5",
    standard: "PAL",
    quality: "auto",
    mode: "disc",
    verify: true,
    alsoIso: false,
    isoPath: "",
    folderPath: "",
    driveId: null,
    menuOn: true,
    menuDesign: null,
    menuStatus: null,
    menuTitle: null,
    menuPlayAll: true,
    menuPerVideo: true,
    menuPreset: "night",
    menuPicture: null,
    menuHighlight: "#AEFF00",
    menuAfter: "menu",
    plan: null,
    drives: null,
    drivesBusy: false,
    build: "idle",
    progress: null,
    done: null,
    log: [],
  };
  // ?mock&demo (розробка) або демо-збірка (VITE_DEMO=1): проєкт із трьома вигаданими відео.
  const demo = import.meta.env.VITE_DEMO === "1";
  if (demo || (import.meta.env.DEV && new URLSearchParams(location.search).has("demo"))) {
    const v = (id: string, name: string, duration: number, chapters: number): Video => ({
      id, path: `C:/Videos/${name}`, name, duration, chapters, defaultChapters: chapters, hasAudio: true, thumb: null,
    });
    return {
      ...base,
      name: "Movie night",
      videos: [v("a", "Ichi The Killer.mkv", 7700, 12), v("b", "Holiday 2025.mp4", 2533, 8), v("c", "Phone clip vertical.mp4", 94, 1)],
      isoPath: "D:\\DVD\\Movie night.iso",
    };
  }
  try {
    const s = JSON.parse(localStorage.getItem(KEY) || "null");
    if (s && typeof s === "object") {
      const videos = Array.isArray(s.videos) ? (s.videos as Video[]).filter((v) => !v.loading && !v.error) : [];
      return { ...base, ...s, videos };
    }
  } catch {
    /* пошкоджений запис — починаємо з чистого */
  }
  return base;
}

let state = initial();
const subs = new Set<() => void>();

export function getState() {
  return state;
}

export function update(patch: Partial<State> | ((s: State) => Partial<State>)) {
  const p = typeof patch === "function" ? patch(state) : patch;
  state = { ...state, ...p };
  if (SAVED.some((k) => k in p)) {
    try {
      const out: Partial<State> = {};
      for (const k of SAVED) (out as Record<string, unknown>)[k] = state[k];
      localStorage.setItem(KEY, JSON.stringify(out));
    } catch {
      /* місця немає — не страшно */
    }
  }
  subs.forEach((f) => f());
}

export function useStore<T>(sel: (s: State) => T): T {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => sel(state),
  );
}

export const uid = () => Math.random().toString(36).slice(2, 9);

export function fromInfo(info: VideoInfo, defaultChapters: number, id = uid()): Video {
  return {
    id,
    path: info.path,
    name: info.name,
    duration: info.duration,
    chapters: defaultChapters,
    defaultChapters,
    hasAudio: info.hasAudio,
    thumb: info.thumb,
  };
}

/** Відео, які вже прочитано без помилок. */
export const readyVideos = (s: State) => s.videos.filter((v) => !v.loading && !v.error);

// ── Меню ────────────────────────────────────────────────
export const HIGHLIGHTS = ["#AEFF00", "#FFFFFF", "#3DD9FF", "#FFC83D"];
export const PRESETS: MenuPreset[] = [
  "night", "graphite", "ocean", "forest", "plum", "sunset", "aurora", "midnight", "ember", "dots", "stripes", "sand", "paper", "rose", "sky",
];

export const stripExt = (n: string) => n.replace(/\.[^./\\]+$/, "");
export const videoLabel = (v: Video) => v.label ?? stripExt(v.name);
export const menuTitle = (s: State) => s.menuTitle ?? (s.name.trim() || t.untitled);

/** Задум меню: збережений або зроблений із налаштувань простого меню (етап 3). */
// Задум за замовчуванням тримаємо, доки не змінилися налаштування, з яких його зроблено:
// інакше в кожного малювання були б нові id елементів (і вибір чи перетягування губилися б).
let lastDefault: { key: string; design: MenuDesign } | null = null;

export function menuDesign(s: State): MenuDesign {
  if (s.menuDesign) return s.menuDesign;
  const input = {
    title: menuTitle(s),
    playAll: s.menuPlayAll,
    perVideo: s.menuPerVideo,
    preset: s.menuPreset,
    picture: s.menuPicture,
    highlight: s.menuHighlight,
    videos: readyVideos(s).map((v) => ({ id: v.id, label: videoLabel(v), chapters: v.marks?.length ?? v.chapters })),
  };
  const key = JSON.stringify(input);
  if (lastDefault?.key !== key) lastDefault = { key, design: defaultDesign(input) };
  return lastDefault.design;
}

/** Меню для збірки і перегляду; null — диск без меню. */
export function menuSpec(s: State): MenuRequest | null {
  if (!s.menuOn) return null;
  const videos = readyVideos(s).map((v) => ({ ...v, label: videoLabel(v).trim() || stripExt(v.name) }));
  return { doc: toDoc(menuDesign(s), videos, s.menuAfter) };
}

// Історія змін меню для «Undo» (не зберігається між запусками).
const history: MenuDesign[] = [];
export const canUndo = () => history.length > 0;

/** Змінює задум меню. `record` — чи можна буде скасувати (під час перетягування — лише на початку). */
export function editDesign(fn: (d: MenuDesign) => MenuDesign, record = true) {
  const cur = menuDesign(state);
  if (record) {
    history.push(cur);
    if (history.length > 60) history.shift();
  }
  update({ menuDesign: fn(structuredClone(cur)) });
}

export function undoDesign() {
  const prev = history.pop();
  if (prev) update({ menuDesign: prev });
}

// ── Формати ─────────────────────────────────────────────
export const fmtDur = (sec: number) => {
  const s = Math.round(sec);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const x = s % 60;
  return (h ? `${h}:${String(m).padStart(2, "0")}` : String(m)) + ":" + String(x).padStart(2, "0");
};
export const GB = 1024 ** 3;
export const fmtGb = (bytes: number) => (bytes / GB).toFixed(2);
export const fmtNum = (n: number, d = 1) => n.toFixed(d);

/** Інтервал глав для підпису «кожні N хв». */
export const chapterEvery = (v: Video) =>
  v.chapters === v.defaultChapters ? 5 : Math.max(1, Math.round(v.duration / v.chapters / 60));

// Зелено-блакитна гама, що пасує до лаймового акценту (вибір Олега, 20.12).
export const VIDEO_COLORS = ["#AEFF00", "#2EE6A6", "#00C8FF", "#E6FF5C", "#5CFF7A", "#3DD9FF", "#C6FF6B", "#1FB89A"];
