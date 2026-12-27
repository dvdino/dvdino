// Стан проєкту й збірки. Один простий сховок на всю програму: сторінки читають його через
// useStore і змінюють через update. Проєкт зберігається між запусками (localStorage).
import { useSyncExternalStore } from "react";
import type { AfterVideo, DiscType, Done, Drive, MenuPreset, MenuSpec, Mode, Plan, Progress, Quality, Standard, VideoInfo } from "./api";
import { t } from "../i18n";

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
  // Меню диска (етап 3).
  menuOn: boolean;
  /** null — така сама, як назва проєкту. */
  menuTitle: string | null;
  menuPlayAll: boolean;
  menuPerVideo: boolean;
  menuPreset: MenuPreset;
  menuPicture: string | null;
  menuHighlight: string;
  menuAfter: AfterVideo;
  // Нижче — не зберігається.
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
  "menuOn", "menuTitle", "menuPlayAll", "menuPerVideo", "menuPreset", "menuPicture", "menuHighlight", "menuAfter",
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
  // Лише для розробки: ?mock&demo показує проєкт із трьома вигаданими відео.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    const v = (id: string, name: string, duration: number, chapters: number): Video => ({
      id, path: `C:/Videos/${name}`, name, duration, chapters, defaultChapters: chapters, hasAudio: true, thumb: null,
    });
    return {
      ...base,
      name: "Summer 2025",
      videos: [v("a", "Olya and Andriy wedding.mp4", 2533, 9), v("b", "Carpathians, summer 2025.mov", 2200, 8), v("c", "Grandpa VHS tape.avi", 1332, 5)],
      isoPath: "D:\\DVD\\Summer 2025.iso",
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
/** Скільки кнопок уміщує просте меню (як MAX_BUTTONS у src-tauri/menu). */
export const MAX_MENU_BUTTONS = 18;
export const HIGHLIGHTS = ["#AEFF00", "#FFFFFF", "#3DD9FF", "#FFC83D"];
export const PRESETS: MenuPreset[] = ["night", "graphite", "ocean", "forest", "plum"];

export const stripExt = (n: string) => n.replace(/\.[^./\\]+$/, "");
export const videoLabel = (v: Video) => v.label ?? stripExt(v.name);
export const menuTitle = (s: State) => s.menuTitle ?? (s.name.trim() || t.untitled);
export const menuButtonCount = (s: State) => (s.menuPlayAll ? 1 : 0) + (s.menuPerVideo ? readyVideos(s).length : 0);

/** Меню для збірки і перегляду; null — диск без меню. */
export function menuSpec(s: State): MenuSpec | null {
  if (!s.menuOn) return null;
  return {
    title: menuTitle(s),
    playAll: s.menuPlayAll,
    playAllLabel: t.pages.editor.playAll,
    items: s.menuPerVideo ? readyVideos(s).map((v) => videoLabel(v).trim() || stripExt(v.name)) : [],
    preset: s.menuPreset,
    highlight: s.menuHighlight,
    picture: s.menuPicture,
    after: s.menuAfter,
  };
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
