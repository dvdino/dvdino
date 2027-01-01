// Дії над проєктом і збіркою.
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import * as api from "./api";
import { editDesign, fromInfo, getState, menuSpec, readyVideos, uid, update, type Video } from "./store";
import { cleanMarks, type ThumbSrc } from "./menuDesign";
import { t } from "../i18n";

const VIDEO_EXT = ["mp4", "mov", "mkv", "avi", "m4v", "mpg", "mpeg", "m2ts", "mts", "ts", "wmv", "webm", "flv", "3gp", "vob", "dv"];

export function isVideoPath(p: string) {
  const ext = p.split(".").pop()?.toLowerCase() ?? "";
  return VIDEO_EXT.includes(ext);
}

/** Додає відео за шляхами: спершу рядки «Читаю файл…», потім справжні дані. */
export async function addPaths(paths: string[]) {
  const list = paths.filter(isVideoPath);
  if (!list.length) return;
  const placeholders: Video[] = list.map((p) => ({
    id: uid(),
    path: p,
    name: p.split(/[\\/]/).pop() ?? p,
    duration: 0,
    chapters: 1,
    defaultChapters: 1,
    hasAudio: true,
    thumb: null,
    loading: true,
  }));
  update((s) => ({ videos: [...s.videos, ...placeholders] }));
  const results = await api.probeVideos(list);
  update((s) => ({
    videos: s.videos.map((v) => {
      const i = placeholders.findIndex((x) => x.id === v.id);
      if (i < 0) return v;
      const r = results[i];
      if (!r || !r.info) return { ...v, loading: false, error: r?.error ?? "Couldn't read the file" };
      return fromInfo(r.info, r.defaultChapters, v.id);
    }),
  }));
}

export async function pickVideos() {
  if (api.MOCK) {
    const files = await api.browserPick("video/*,." + VIDEO_EXT.join(",."), true);
    return addPaths(files.map((f) => `C:/Videos/${f.name}`));
  }
  const r = await open({ multiple: true, title: t.pages.project.pickTitle, filters: [{ name: t.pages.project.videoFilter, extensions: VIDEO_EXT }] });
  if (!r) return;
  await addPaths(Array.isArray(r) ? r : [r]);
}

const IMAGE_EXT = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif"];

/** Фото для фону екрана `screen` (id) або шаблону меню глав (`null`). */
/** Вибрати картинку (фон меню, кадр глави чи відео). Повертає шлях або null. */
export async function pickImage(): Promise<string | null> {
  const e = t.pages.editor;
  const r = api.MOCK
    ? await api.browserPick("image/*", false).then((f) => (f[0] ? `${URL.createObjectURL(f[0])}#${f[0].name}` : null))
    : await open({ multiple: false, title: e.pictureTitle, filters: [{ name: e.pictureFilter, extensions: IMAGE_EXT }] });
  return !r || Array.isArray(r) ? null : r;
}

/** Свій кадр глави: момент із відео або картинка; null — кадр за замовчуванням. */
export function setChapterThumb(id: string, index: number, src: ThumbSrc | null) {
  update((s) => ({
    videos: s.videos.map((v) => {
      if (v.id !== id) return v;
      const list = [...(v.chapterThumbs ?? [])];
      while (list.length <= index) list.push(null);
      list[index] = src;
      return { ...v, chapterThumbs: list };
    }),
  }));
}

/** Кадр відео в меню вибору відео; undefined — за замовчуванням. */
export function setMenuThumb(id: string, src: ThumbSrc | undefined) {
  update((s) => ({ videos: s.videos.map((v) => (v.id === id ? { ...v, menuThumb: src } : v)) }));
}

export async function pickMenuPicture(screen: string | null) {
  const r = await pickImage();
  if (!r) return;
  editDesign((d) => {
    const bg = screen === null ? d.chapters.bg : d.screens.find((x) => x.id === screen)?.bg;
    if (bg) {
      if (!bg.picture && bg.dim === 0) bg.dim = 35;
      bg.picture = r;
    }
    return d;
  });
}

/** Своє відео для фону екрана `screen` (id) або меню глав (`null`): рухоме меню-петля. */
export async function pickMenuVideo(screen: string | null) {
  const e = t.pages.editor;
  let path: string | null = null;
  let duration = 60;
  if (api.MOCK) {
    const [f] = await api.browserPick("video/*", false);
    if (!f) return;
    path = `${URL.createObjectURL(f)}#${f.name}`;
  } else {
    const r = await open({ multiple: false, title: e.videoTitle, filters: [{ name: e.videoFilter, extensions: VIDEO_EXT }] });
    if (!r || Array.isArray(r)) return;
    path = r;
    const [p] = await api.probeVideos([r]);
    if (p?.error || !p?.info) return;
    duration = p.info.duration;
  }
  editDesign((d) => {
    const bg = screen === null ? d.chapters.bg : d.screens.find((x) => x.id === screen)?.bg;
    if (bg) {
      bg.video = path;
      bg.videoDuration = duration;
      bg.videoStart = duration > 40 ? 10 : 0;
      bg.loopSecs ??= 15;
      bg.smooth ??= true;
      if (bg.dim === 0) bg.dim = 20;
    }
    return d;
  });
}

const FONT_EXT = ["ttf", "otf", "ttc", "otc"];

/** Свій файл шрифту для напису. Повертає шлях і назву (з імені файлу). */
export async function pickFontFile(): Promise<{ path: string; name: string } | null> {
  const e = t.pages.editor;
  if (api.MOCK) {
    // У браузері шрифт реєструється на сторінці й шукається за назвою.
    const [f] = await api.browserPick(".ttf,.otf,.woff,.woff2", false);
    if (!f) return null;
    const name = f.name.replace(/\.[^.]+$/, "");
    try {
      const face = new FontFace(name, await f.arrayBuffer());
      await face.load();
      document.fonts.add(face);
    } catch {
      return null;
    }
    return { path: `browser:${name}`, name };
  }
  const r = await open({ multiple: false, title: e.fontFileTitle, filters: [{ name: e.fontFilter, extensions: FONT_EXT }] });
  if (!r || Array.isArray(r)) return null;
  return { path: r, name: (r.split(/[\\/]/).pop() ?? r).replace(/\.[^.]+$/, "") };
}

export function setVideoLabel(id: string, label: string) {
  update((s) => ({ videos: s.videos.map((v) => (v.id === id ? { ...v, label } : v)) }));
}

export function removeVideo(id: string) {
  update((s) => ({ videos: s.videos.filter((v) => v.id !== id) }));
}

export function setChapters(id: string, n: number) {
  const c = Math.max(1, Math.min(99, Math.round(n) || 1));
  // Нова кількість замінює глави, виставлені вручну в редакторі меню.
  update((s) => ({ videos: s.videos.map((v) => (v.id === id ? { ...v, chapters: c, marks: undefined } : v)) }));
}

export function setChapterNames(id: string, names: string[]) {
  update((s) => ({ videos: s.videos.map((v) => (v.id === id ? { ...v, chapterNames: names } : v)) }));
}

/** Свої глави відео з редактора меню: початки (секунди), назви і свої кадри. */
export function setChapterMarks(id: string, marks: number[] | undefined, names: string[], thumbs?: (ThumbSrc | null)[]) {
  update((s) => ({
    videos: s.videos.map((v) => {
      if (v.id !== id) return v;
      const m = marks ? cleanMarks(marks, v.duration) : undefined;
      return { ...v, marks: m, chapters: m ? m.length : v.defaultChapters, chapterNames: names, chapterThumbs: thumbs ?? v.chapterThumbs };
    }),
  }));
}

export async function refreshPlan() {
  const s = getState();
  const menuSecs = s.menuOn ? (s.menuStatus?.movingSecs ?? 0) : 0;
  const plan = await api.planDisc(readyVideos(s).map((v) => v.duration), s.disc, s.quality, menuSecs);
  update({ plan });
}

export async function refreshDrives() {
  if (!api.inApp()) return;
  update({ drivesBusy: true });
  try {
    const drives = await api.listDrives();
    const s = getState();
    const keep = drives.find((d) => d.id === s.driveId);
    update({ drives, driveId: keep ? keep.id : (drives[0]?.id ?? null) });
  } catch (e) {
    update({ drives: [] });
    console.error(e);
  } finally {
    update({ drivesBusy: false });
  }
}

const safeName = (s: string) => (s.trim() || "DVDino").replace(/[\\/:*?"<>|]+/g, " ").trim();

export async function chooseIsoPath(): Promise<string | null> {
  const s = getState();
  if (api.MOCK) {
    const p = s.isoPath || `D:\\DVD\\${safeName(s.name)}.iso`;
    update({ isoPath: p });
    return p;
  }
  const r = await save({
    title: t.pages.burn.modeIso,
    defaultPath: s.isoPath || `${safeName(s.name)}.iso`,
    filters: [{ name: t.pages.burn.isoFilter, extensions: ["iso"] }],
  });
  if (!r) return null;
  const p = r.toLowerCase().endsWith(".iso") ? r : `${r}.iso`;
  update({ isoPath: p });
  return p;
}

export async function chooseFolder(): Promise<string | null> {
  if (api.MOCK) {
    const p = getState().folderPath || "D:\\DVD\\VIDEO_TS";
    update({ folderPath: p });
    return p;
  }
  const r = await open({ directory: true, title: t.pages.burn.modeFolder, defaultPath: getState().folderPath || undefined });
  if (!r || Array.isArray(r)) return null;
  update({ folderPath: r });
  return r;
}

export async function startBuild() {
  const s = getState();
  let output: api.BuildRequest["output"];
  if (s.mode === "disc") {
    if (!s.driveId) return;
    let alsoIso: string | null = null;
    if (s.alsoIso) {
      alsoIso = s.isoPath || (await chooseIsoPath());
      if (!alsoIso) return;
    }
    output = { kind: "disc", driveId: s.driveId, verify: s.verify, alsoIso };
  } else if (s.mode === "iso") {
    const p = s.isoPath || (await chooseIsoPath());
    if (!p) return;
    output = { kind: "iso", path: p };
  } else {
    const p = s.folderPath || (await chooseFolder());
    if (!p) return;
    output = { kind: "folder", path: p };
  }
  const req: api.BuildRequest = {
    name: s.name.trim() || t.untitled,
    videos: readyVideos(s).map((v) => ({
      path: v.path,
      name: v.name,
      duration: v.duration,
      chapters: v.chapters,
      hasAudio: v.hasAudio,
      marks: v.marks?.length ? v.marks : null,
    })),
    standard: s.standard,
    disc: s.disc,
    quality: s.quality,
    output,
    menu: menuSpec(s),
  };
  update({ build: "running", progress: null, done: null, log: [] });
  try {
    await api.startBuild(req);
  } catch (e) {
    update({ build: "done", done: { ok: false, cancelled: false, error: String(e), output: null } });
  }
}

export async function cancelBuild() {
  const step = getState().progress?.step;
  if (step === "burn" || step === "verify") {
    const yes = api.MOCK || (await ask(t.pages.burn.cancelBurnQ, { title: t.pages.burn.cancelTitle, kind: "warning" }));
    if (!yes) return;
  }
  await api.cancelBuild();
}

/** Підписка на події збірки — один раз на запуск програми. */
export async function wireBuildEvents() {
  return api.onBuildEvents({
    progress: (p) => update({ progress: p, build: "running" }),
    log: (l) => update((s) => ({ log: [...s.log.slice(-400), l] })),
    done: (d) => {
      update({ build: "done", done: d });
      if (getState().mode === "disc") void refreshDrives();
    },
  });
}
