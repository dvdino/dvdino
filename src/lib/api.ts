// Звʼязок інтерфейсу з Rust-частиною DVDino (команди Tauri та події збірки).
// У браузері (?mock, лише під час розробки) відповідає вигаданими даними, щоб можна було
// подивитися сторінки без програми.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Doc } from "./menuDesign";

export type Standard = "PAL" | "NTSC";
export type DiscType = "DVD-5" | "DVD-9";
export type Quality = "best" | "auto" | "compact";
export type Mode = "disc" | "iso" | "folder";
export type Step = "encode" | "menu" | "author" | "iso" | "burn" | "verify";
export type MenuPreset =
  | "night"
  | "graphite"
  | "ocean"
  | "forest"
  | "plum"
  | "sunset"
  | "aurora"
  | "midnight"
  | "ember"
  | "dots"
  | "stripes"
  | "sand"
  | "paper"
  | "rose"
  | "sky"
  // Лише з шаблонів (у списку фонів їх немає).
  | "cinema"
  | "tape"
  | "party";

/** Шари рухомого меню для перегляду (src-tauri/src/menu.rs, MotionPreview). */
export type MotionPreview = {
  /** Фон без затемнення й написів. */
  base: string;
  /** Кадри свого відео (fps кадрів на секунду); порожньо — фон нерухомий. */
  frames: string[];
  fps: number;
  /** Написи й підсвічена кнопка на прозорому тлі. */
  overlay: string;
  highlight: string;
  /** Лише в браузері: своє відео грає прямо з файлу. */
  videoUrl?: string;
};
export type AfterVideo = "menu" | "next";

/** Меню диска для Rust-частини (крейт dvdino-menu). */
export type MenuRequest = { doc: Doc };

export type Target =
  | { type: "playAll" }
  | { type: "play"; video: number }
  | { type: "chapter"; video: number; chapter: number }
  | { type: "page"; page: number };
export type ItemKind = "text" | "button" | "bar" | "thumb" | "grid";
/** Одна річ на сторінці меню: прямокутник у кадрі 720×540. */
export type MenuItem = {
  el: string | null;
  role: string | null;
  kind: ItemKind;
  x: number;
  y: number;
  w: number;
  h: number;
  label: string;
  button: number | null;
  target: Target | null;
  missingFont?: boolean;
};
export type PageKind =
  | { type: "screen"; screen: number }
  | { type: "picker" }
  | { type: "chapters"; video: number; page: number; pages: number };
export type MenuPage = { key: string; name: string; kind: PageKind; items: MenuItem[]; buttons: number[]; nav: [number, number, number, number][] };
export type ProblemKind = "noAction" | "outsideSafe" | "overlap" | "noButtons" | "tooManyButtons" | "missingFont";
export type Problem = { kind: ProblemKind; page: string; pageName: string; el: string | null; label: string; blocks: boolean };
export type MenuPreview = {
  png: string;
  page: MenuPage;
  pages: { key: string; name: string; kind: PageKind }[];
  problems: Problem[];
  motion?: MotionPreview | null;
  /** Секунд рухомих меню на диску (для розрахунку місця). */
  movingSecs?: number;
};

export type VideoInfo = {
  path: string;
  name: string;
  sizeBytes: number;
  duration: number;
  width: number;
  height: number;
  fps: number;
  aspect: number;
  hasAudio: boolean;
  audioChannels: number;
  thumb: string | null;
};

export type ProbeResult = { path: string; info: VideoInfo | null; defaultChapters: number; error: string | null };

export type Plan = {
  videoKbps: number;
  totalSeconds: number;
  totalBytes: number;
  capacityBytes: number;
  fits: boolean;
  sizes: number[];
};

export type Drive = {
  id: string;
  letter: string;
  name: string;
  media: "none" | "unsupported" | "dvd";
  kind: string | null;
  dualLayer: boolean;
  rewritable: boolean;
  blank: boolean;
  freeBytes: number;
};

export type Progress = {
  steps: Step[];
  step: Step;
  percent: number;
  stepPercent: number;
  item: number;
  items: number;
  itemName: string;
  elapsed: number;
  remaining: number | null;
};

export type Done = { ok: boolean; cancelled: boolean; error: string | null; output: string | null };

export type BuildRequest = {
  name: string;
  videos: { path: string; name: string; duration: number; chapters: number; hasAudio: boolean; marks: number[] | null }[];
  standard: Standard;
  disc: DiscType;
  quality: Quality;
  output:
    | { kind: "disc"; driveId: string; verify: boolean; alsoIso: string | null }
    | { kind: "iso"; path: string }
    | { kind: "folder"; path: string };
  menu: MenuRequest | null;
};

// Демо-збірка для перегляду дизайну (VITE_DEMO=1) теж працює на вигаданих даних.
export const DEMO = import.meta.env.VITE_DEMO === "1";
export const MOCK = DEMO || (import.meta.env.DEV && new URLSearchParams(location.search).has("mock"));
export const inApp = () => isTauri() || MOCK;

/** Перегляд у браузері: звичайне вікно вибору файлів замість вікна Windows. */
export function browserPick(accept: string, multiple: boolean): Promise<File[]> {
  return new Promise((resolve) => {
    const i = document.createElement("input");
    i.type = "file";
    i.accept = accept;
    i.multiple = multiple;
    i.onchange = () => resolve([...(i.files ?? [])]);
    i.oncancel = () => resolve([]);
    i.click();
  });
}

// ── Розрахунок для режиму перегляду в браузері (той самий, що в src-tauri/src/dvd.rs) ──
const CAP = { "DVD-5": 2_295_104 * 2048, "DVD-9": 4_148_992 * 2048 } as const;
function mockPlan(durations: number[], disc: DiscType, q: Quality): Plan {
  const total = durations.reduce((a, b) => a + b, 0);
  const auto = total > 0 ? Math.floor(((CAP[disc] * 0.965 - 4 * 1024 * 1024) * 8) / 1.035 / total / 1000 - 192) : 9000;
  const kbps = q === "best" ? 8000 : q === "compact" ? 4000 : Math.min(9000, Math.max(2000, auto));
  const sizes = durations.map((d) => Math.ceil(((d * (kbps + 192) * 1000) / 8) * 1.035));
  const totalBytes = sizes.reduce((a, b) => a + b, 0) + 1024 * 1024;
  return { videoKbps: kbps, totalSeconds: total, totalBytes, capacityBytes: CAP[disc], fits: totalBytes <= CAP[disc], sizes };
}

export async function planDisc(durations: number[], disc: DiscType, quality: Quality, menuSeconds = 0): Promise<Plan> {
  if (MOCK || !isTauri()) return mockPlan(durations, disc, quality);
  return invoke<Plan>("plan_disc", { durations, disc, quality, menuSeconds });
}

export async function menuPreview(menu: MenuRequest, page: string, selected: number | null, pressed: boolean): Promise<MenuPreview> {
  if (MOCK || !isTauri()) {
    // У браузері меню малює спрощена копія Rust-коду (лише для перегляду дизайну).
    const { mockPreview } = await import("./mockMenu");
    return mockPreview(menu.doc, page, selected, pressed);
  }
  return invoke<MenuPreview>("menu_preview", { menu, page, selected, pressed });
}

/** Шрифт, встановлений на комп'ютері (src-tauri/menu/src/fonts.rs). */
export type InstalledFont = { name: string; family: string; path: string; index: number };

let fontsCache: Promise<InstalledFont[]> | null = null;
/** Шрифти на комп'ютері. Список читається один раз (це кілька секунд на Windows). */
export function listFonts(): Promise<InstalledFont[]> {
  if (!fontsCache) {
    fontsCache =
      MOCK || !isTauri()
        ? // У браузері — шрифти, які зазвичай є в системі; browser: означає «шукати за назвою».
          Promise.resolve(
            ["Arial", "Arial Black", "Comic Sans MS", "Courier New", "Georgia", "Impact", "Times New Roman", "Trebuchet MS", "Verdana"].map((n) => ({
              name: n,
              family: n,
              path: `browser:${n}`,
              index: 0,
            })),
          )
        : invoke<InstalledFont[]>("list_fonts").catch(() => []);
  }
  return fontsCache;
}

export async function probeVideos(paths: string[]): Promise<ProbeResult[]> {
  if (MOCK) {
    await new Promise((r) => setTimeout(r, 600));
    return paths.map((p, i) => ({
      path: p,
      defaultChapters: 9,
      error: null,
      info: {
        path: p,
        name: p.split(/[\\/]/).pop() ?? p,
        sizeBytes: 3.1e9,
        duration: 2533 + i * 300,
        width: 1920,
        height: 1080,
        fps: 25,
        aspect: 1.78,
        hasAudio: true,
        audioChannels: 2,
        thumb: null,
      },
    }));
  }
  return invoke<ProbeResult[]>("probe_videos", { paths });
}

export async function listDrives(): Promise<Drive[]> {
  if (MOCK) {
    await new Promise((r) => setTimeout(r, 300));
    return [
      { id: "mock", letter: "E:", name: "DVD-RW drive", media: "dvd", kind: "DVD-R", dualLayer: false, rewritable: false, blank: true, freeBytes: 4_700_372_992 },
    ];
  }
  return invoke<Drive[]>("list_drives");
}

export async function startBuild(req: BuildRequest): Promise<void> {
  if (MOCK) return mockRun(req);
  return invoke("start_build", { req });
}

export async function cancelBuild(): Promise<void> {
  if (MOCK) {
    mockCancel = true;
    return;
  }
  return invoke("cancel_build");
}

type Handlers = { progress: (p: Progress) => void; log: (l: string) => void; done: (d: Done) => void };
let mockHandlers: Handlers | null = null;
let mockCancel = false;

export async function onBuildEvents(h: Handlers): Promise<UnlistenFn> {
  if (MOCK) {
    mockHandlers = h;
    return () => (mockHandlers = null);
  }
  const u = await Promise.all([
    listen<Progress>("build-progress", (e) => h.progress(e.payload)),
    listen<string>("build-log", (e) => h.log(e.payload)),
    listen<Done>("build-done", (e) => h.done(e.payload)),
  ]);
  return () => u.forEach((f) => f());
}

// Імітація збірки для перегляду в браузері.
function mockRun(req: BuildRequest) {
  mockCancel = false;
  const head: Step[] = req.menu ? ["encode", "menu", "author"] : ["encode", "author"];
  const steps: Step[] =
    req.output.kind === "folder"
      ? head
      : req.output.kind === "iso"
        ? [...head, "iso"]
        : [...head, ...(req.output.alsoIso ? (["iso"] as Step[]) : []), "burn", ...(req.output.verify ? (["verify"] as Step[]) : [])];
  let p = 0;
  const started = Date.now();
  const timer = setInterval(() => {
    const h = mockHandlers;
    if (mockCancel) {
      clearInterval(timer);
      h?.done({ ok: false, cancelled: true, error: null, output: null });
      return;
    }
    p = Math.min(100, p + 0.8);
    const idx = Math.min(steps.length - 1, Math.floor((p / 100) * steps.length));
    const n = req.videos.length;
    const item = Math.min(n, Math.floor((p / 100) * steps.length * n) + 1);
    h?.progress({
      steps,
      step: steps[idx],
      percent: p,
      stepPercent: ((p / 100) * steps.length - idx) * 100,
      item,
      items: n,
      itemName: req.videos[item - 1]?.name ?? "",
      elapsed: (Date.now() - started) / 1000,
      remaining: p > 2 ? (((Date.now() - started) / 1000) * (100 - p)) / p : null,
    });
    if (p % 8 < 0.8) h?.log(`frame=${Math.round(p * 300)} fps=88 q=4.0 time=00:${String(Math.floor(p / 2)).padStart(2, "0")}:00`);
    if (p >= 100) {
      clearInterval(timer);
      h?.done({ ok: true, cancelled: false, error: null, output: req.output.kind === "disc" ? null : req.output.path });
    }
  }, 80);
}
