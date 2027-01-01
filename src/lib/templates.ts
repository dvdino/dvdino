// Шаблони меню (етап 5). Шаблон — це розкладка й вигляд: фон, анімація, шрифти, кольори,
// підсвітка, розміщення кнопок і меню глав. Написи, кнопки та їхні дії людини лишаються,
// своє фото чи відео під меню теж. Undo повертає все як було.
import type { MenuPreset } from "./api";
import type { Anim } from "./motion";
import { newEl, SAFE, type Bg, type El, type FontId, type Frame, type Look, type MenuDesign } from "./menuDesign";

export type TemplateKey = "clean" | "cinema" | "gallery" | "album" | "tape" | "party" | "travel" | "winter";

type Layout = "listLeft" | "listCenter" | "rowBottom" | "rowCinema" | "pictures";

type Spec = {
  key: TemplateKey;
  name: string;
  preset: MenuPreset;
  anim: Anim;
  /** Затемнення над своїм фото чи відео. */
  photoDim: number;
  titleFont: FontId;
  titleSize: number;
  textFont: FontId;
  btnFont: FontId;
  titleColor: string;
  textColor: string;
  btnColor: string;
  highlight: string;
  look: Look;
  layout: Layout;
  /** Смужка під назвою (колір) або без неї. */
  bar: string | null;
  btnSize: number;
  frame: Frame;
  perPage: 4 | 6 | 9;
  /** Розміщення сітки глав. */
  grid: { x: number; y: number; w: number; h: number };
  center: boolean;
  spacing: number;
};

export const TEMPLATES: Spec[] = [
  { key: "clean", name: "Clean", preset: "night", anim: "light", photoDim: 35, titleFont: "manropeXbold", titleSize: 54, textFont: "manrope", btnFont: "manrope",
    titleColor: "#FFFFFF", textColor: "#C9D2C0", btnColor: "#FFFFFF", highlight: "#AEFF00", look: "plate", layout: "listLeft", bar: "#AEFF00", btnSize: 24,
    frame: "rounded", perPage: 6, grid: { x: 72, y: 146, w: 576, h: 290 }, center: false, spacing: 0 },
  { key: "cinema", name: "Cinema", preset: "cinema", anim: "grain", photoDim: 55, titleFont: "serif", titleSize: 62, textFont: "manrope", btnFont: "manrope",
    titleColor: "#F4EEE2", textColor: "#E9C47A", btnColor: "#E6E0D2", highlight: "#E9C47A", look: "text", layout: "rowCinema", bar: "#6B5A38", btnSize: 16,
    frame: "square", perPage: 4, grid: { x: 72, y: 150, w: 576, h: 280 }, center: true, spacing: 1.5 },
  { key: "gallery", name: "Gallery", preset: "graphite", anim: "lines", photoDim: 50, titleFont: "manropeXbold", titleSize: 38, textFont: "manrope", btnFont: "manrope",
    titleColor: "#FFFFFF", textColor: "#A8ADA2", btnColor: "#FFFFFF", highlight: "#AEFF00", look: "outline", layout: "pictures", bar: null, btnSize: 16,
    frame: "rounded", perPage: 9, grid: { x: 72, y: 130, w: 576, h: 306 }, center: false, spacing: 0 },
  { key: "album", name: "Album", preset: "paper", anim: "dust", photoDim: 20, titleFont: "serif", titleSize: 50, textFont: "manrope", btnFont: "serif",
    titleColor: "#4A3426", textColor: "#8B6E58", btnColor: "#4A3426", highlight: "#B5532E", look: "outline", layout: "pictures", bar: null, btnSize: 20,
    frame: "photo", perPage: 4, grid: { x: 190, y: 140, w: 340, h: 296 }, center: true, spacing: 0 },
  { key: "tape", name: "Home tape", preset: "tape", anim: "grain", photoDim: 45, titleFont: "mono", titleSize: 44, textFont: "mono", btnFont: "mono",
    titleColor: "#FFFFFF", textColor: "#38E8FF", btnColor: "#E8ECFF", highlight: "#FF3DA8", look: "plate", layout: "listLeft", bar: null, btnSize: 20,
    frame: "square", perPage: 6, grid: { x: 72, y: 146, w: 576, h: 290 }, center: false, spacing: 0 },
  { key: "party", name: "Party", preset: "party", anim: "confetti", photoDim: 30, titleFont: "manropeXbold", titleSize: 70, textFont: "manropeXbold", btnFont: "manropeXbold",
    titleColor: "#FFFFFF", textColor: "#3A0E2E", btnColor: "#FFFFFF", highlight: "#FFFFFF", look: "plate", layout: "listCenter", bar: null, btnSize: 22,
    frame: "rounded", perPage: 6, grid: { x: 72, y: 130, w: 576, h: 300 }, center: true, spacing: 0 },
  { key: "travel", name: "Travel", preset: "sunset", anim: "zoom", photoDim: 20, titleFont: "manropeXbold", titleSize: 56, textFont: "manrope", btnFont: "manrope",
    titleColor: "#FFFFFF", textColor: "#F0E2D2", btnColor: "#FFFFFF", highlight: "#FFFFFF", look: "plate", layout: "rowBottom", bar: null, btnSize: 18,
    frame: "rounded", perPage: 4, grid: { x: 72, y: 150, w: 576, h: 280 }, center: false, spacing: 0 },
  { key: "winter", name: "Winter", preset: "midnight", anim: "snow", photoDim: 40, titleFont: "serif", titleSize: 54, textFont: "manrope", btnFont: "manrope",
    titleColor: "#FFFFFF", textColor: "#BFE0FF", btnColor: "#EAF4FF", highlight: "#BFE0FF", look: "outline", layout: "listCenter", bar: null, btnSize: 21,
    frame: "rounded", perPage: 6, grid: { x: 72, y: 130, w: 576, h: 300 }, center: true, spacing: 0 },
];

export const templateOf = (key: string | undefined) => TEMPLATES.find((t) => t.key === key);

const isPictureAction = (e: El) => e.kind === "button" && (e.action.type === "play" || (e.action.type === "chapters" && e.action.video !== null));

/** Фон за шаблоном: своє фото чи відео лишається, анімація й інше — з шаблону. */
function applyBg(bg: Bg, s: Spec): Bg {
  const own = !!bg.picture || !!bg.video;
  return {
    ...bg,
    preset: s.preset,
    color: null,
    anim: s.anim,
    dim: own ? Math.max(bg.dim, s.photoDim) : 0,
    loopSecs: bg.loopSecs ?? 15,
    smooth: bg.smooth ?? true,
  };
}

/** Розставляє кнопки стовпцем (ліворуч чи по центру) у межах [top, bottom]. */
function column(btns: El[], s: Spec, x: number, top: number, bottom: number, align: "left" | "center") {
  const n = btns.length;
  if (!n) return;
  const cols = n <= 6 ? 1 : n <= 12 ? 2 : 3;
  const rows = Math.ceil(n / cols);
  const step0 = s.btnSize * 2.05;
  const size = Math.max(13, Math.min(s.btnSize, (bottom - top) / (rows * 2.05)));
  const step = Math.min(step0, (size * 2.05 * (bottom - top)) / Math.max(1, rows * size * 2.05));
  const colw = (SAFE.w + 24) / cols;
  btns.forEach((b, i) => {
    const c = Math.floor(i / rows);
    const r = i % rows;
    b.size = Math.round(size * 10) / 10;
    b.align = cols > 1 ? "left" : align;
    b.x = Math.round(cols > 1 ? SAFE.x + c * colw : x);
    b.y = Math.round(top + r * step);
  });
}

/** Кнопки в рядок (з переносом), вирівняні ліворуч чи по центру. */
function row(btns: El[], s: Spec, y: number, centered: boolean, measure: (e: El) => number): number {
  if (!btns.length) return y;
  let size = s.btnSize;
  const gap = () => size * 1.1;
  const widths = () => btns.map((b) => measure({ ...b, size }));
  let lines: El[][] = [];
  for (let tries = 0; tries < 8; tries++) {
    lines = [[]];
    let used = 0;
    const ws = widths();
    btns.forEach((b, i) => {
      const w = ws[i];
      if (lines[lines.length - 1].length && used + gap() + w > SAFE.w) {
        lines.push([]);
        used = 0;
      }
      used += (lines[lines.length - 1].length ? gap() : 0) + w;
      lines[lines.length - 1].push(b);
    });
    if (lines.length <= 2) break;
    size = Math.max(12, size - 1.5);
  }
  const lineH = size * 2.1;
  lines.forEach((line, li) => {
    const ws = line.map((b) => measure({ ...b, size }));
    const total = ws.reduce((a, w) => a + w, 0) + gap() * (line.length - 1);
    let x = centered ? 360 - total / 2 : SAFE.x;
    line.forEach((b, i) => {
      b.size = Math.round(size * 10) / 10;
      b.align = "left";
      b.x = Math.round(x);
      b.y = Math.round(y - (lines.length - 1 - li) * lineH);
      x += ws[i] + gap();
    });
  });
  // Верх першого рядка.
  return y - (lines.length - 1) * lineH;
}

/** Ширина кнопки (приблизно, як у розкладці Rust). */
function btnWidth(e: El) {
  const k = e.font === "mono" ? 0.62 : e.font === "serif" ? 0.5 : 0.56;
  const icon = e.icon === "play" ? e.size * 1.15 : e.icon === "none" ? 0 : e.size * 1.02;
  return e.text.length * e.size * k + e.text.length * e.spacing + icon + (2 * e.size * 20) / 26;
}

function layoutScreen(els: El[], s: Spec, main: boolean): El[] {
  const texts = els.filter((e) => e.kind === "text");
  const btns = els.filter((e) => e.kind === "button");
  const title = texts.find((e) => e.id === "title") ?? [...texts].sort((a, b) => b.size - a.size)[0];
  const others = texts.filter((e) => e !== title);
  const out: El[] = [];
  const centerText = s.center || s.layout === "listCenter";
  // Назва.
  let below = 60;
  if (title) {
    const size = main ? s.titleSize : Math.round(s.titleSize * 0.8);
    Object.assign(title, { font: s.titleFont, size, color: s.titleColor, spacing: 0, fontFile: undefined, fontIndex: undefined, fontName: undefined });
    if (s.layout === "rowBottom") Object.assign(title, { x: SAFE.x, y: 300, align: "left" });
    else if (s.layout === "rowCinema") Object.assign(title, { x: 360, y: 150, align: "center" });
    else Object.assign(title, { x: centerText ? 360 : SAFE.x, y: s.layout === "pictures" ? 58 : 64, align: centerText ? "center" : "left" });
    below = title.y + size * 1.25;
    out.push(title);
  }
  // Інші написи — під назвою.
  for (const t of others) {
    Object.assign(t, { font: s.textFont, color: s.textColor, size: Math.min(t.size, 16), spacing: 3, fontFile: undefined, fontIndex: undefined, fontName: undefined });
    t.align = title?.align ?? "left";
    t.x = title?.x ?? SAFE.x;
    t.y = Math.round(below);
    below += t.size * 1.9;
    out.push(t);
  }
  // Смужка.
  if (s.bar && s.layout !== "rowCinema") {
    const bar = els.find((e) => e.kind === "bar") ?? newEl("bar", { id: "bar" });
    Object.assign(bar, { color: s.bar, size: 44, align: title?.align ?? "left", x: title?.x ?? SAFE.x, y: Math.round(below + 4) });
    below += 24;
    out.push(bar);
  }
  let cinemaBar: El | null = null;
  if (s.layout === "rowCinema") {
    cinemaBar = els.find((e) => e.kind === "bar") ?? newEl("bar", { id: "bar" });
    Object.assign(cinemaBar, { color: s.bar ?? "#6B5A38", size: 560, align: "center", x: 360 });
    out.push(cinemaBar);
  }
  // Кнопки.
  for (const b of btns) {
    Object.assign(b, { font: s.btnFont, color: s.btnColor, spacing: s.spacing, fontFile: undefined, fontIndex: undefined, fontName: undefined });
    b.picture = s.layout === "pictures" && isPictureAction(b);
    if (b.picture) b.frame = s.frame;
  }
  const top = s.layout === "pictures" ? below + 18 : Math.max(below + 22, 190);
  switch (s.layout) {
    case "listLeft":
      column(btns, s, SAFE.x + 8, top, 470, "left");
      break;
    case "listCenter":
      column(btns, s, 360, top, 470, "center");
      break;
    case "rowBottom":
      row(btns, s, 430, false, btnWidth);
      break;
    case "rowCinema": {
      const first = row(btns, s, 424, true, btnWidth);
      if (cinemaBar) cinemaBar.y = Math.round(first - 22);
      break;
    }
    case "pictures": {
      const pics = btns.filter((b) => b.picture);
      const rest = btns.filter((b) => !b.picture);
      const n = pics.length;
      const cols = s.key === "album" ? (n === 4 ? 2 : Math.min(3, Math.max(1, n))) : n <= 1 ? 1 : n <= 4 ? 2 : n <= 9 ? 3 : 4;
      const rows = Math.max(1, Math.ceil(n / cols));
      const areaTop = top - 8;
      const areaBottom = rest.length && s.key !== "gallery" ? 412 : 478;
      const gapX = 30;
      const capH = s.btnSize * 1.9 + (s.frame === "photo" ? 10 : 0);
      const wByCols = (SAFE.w - gapX * (cols - 1)) / cols;
      const wByRows = ((areaBottom - areaTop - rows * capH - (rows - 1) * 14) / rows) / 0.75;
      const pw = Math.max(80, Math.min(220, wByCols, wByRows));
      const cellH = pw * 0.75 + capH + 14;
      const totalW = cols * pw + (cols - 1) * gapX;
      pics.forEach((b, i) => {
        const c = i % cols;
        const r = Math.floor(i / cols);
        const inRow = Math.min(cols, n - r * cols);
        const rowW = inRow * pw + (inRow - 1) * gapX;
        const x0 = 360 - (s.center ? rowW : totalW) / 2;
        b.pictureW = Math.round(pw);
        b.align = "center";
        b.size = Math.min(s.btnSize, 18);
        b.x = Math.round(x0 + c * (pw + gapX) + pw / 2);
        b.y = Math.round(areaTop + r * cellH);
      });
      if (s.key === "gallery") {
        // «Play all» і «Chapters» — угорі праворуч, навпроти назви.
        rest.forEach((b, i) => Object.assign(b, { size: 16, align: "right", x: SAFE.x + SAFE.w, y: 60 + i * 36 }));
      } else row(rest, s, 440, true, btnWidth);
      break;
    }
  }
  out.push(...btns);
  // Смужки, яким немає місця в шаблоні, прибираємо (Undo поверне).
  return out;
}

/** Застосовує шаблон до всього меню. */
export function applyTemplate(design: MenuDesign, key: TemplateKey): MenuDesign {
  const s = templateOf(key);
  if (!s) return design;
  const d: MenuDesign = structuredClone(design);
  d.template = key;
  d.look = s.look;
  d.highlight = s.highlight;
  d.screens = d.screens.map((sc, i) => ({ ...sc, bg: applyBg(sc.bg, s), elements: layoutScreen(sc.elements, s, i === 0) }));
  const ch = d.chapters;
  ch.bg = applyBg(ch.bg, s);
  ch.perPage = s.perPage;
  ch.frame = s.frame;
  ch.pictures = true;
  ch.slots = [];
  ch.pickerSlots = [];
  ch.pickerPictures = s.layout === "pictures";
  // Назва, під нею підзаголовок, а сітка глав — нижче підзаголовка.
  const tsize = Math.round(s.titleSize * 0.72);
  const subY = Math.round(58 + tsize * 1.22);
  const gy = Math.max(s.grid.y, subY + 30);
  ch.grid = { ...s.grid, y: gy, h: s.grid.y + s.grid.h - gy };
  ch.labelColor = s.btnColor;
  for (const e of ch.elements) {
    e.fontFile = undefined;
    e.fontIndex = undefined;
    e.fontName = undefined;
    if (e.role === "title") Object.assign(e, { font: s.titleFont, size: tsize, color: s.titleColor, align: s.center ? "center" : "left", x: s.center ? 360 : SAFE.x, y: 58 });
    else if (e.role === "subtitle") Object.assign(e, { font: s.textFont, color: s.textColor, align: s.center ? "center" : "left", x: s.center ? 360 : SAFE.x + 2, y: subY, spacing: 2.6 });
    else if (e.kind === "button") Object.assign(e, { font: s.btnFont, color: s.btnColor, size: Math.min(18, s.btnSize), spacing: s.spacing });
    else if (e.kind === "text") Object.assign(e, { font: s.textFont, color: s.textColor });
    else if (e.kind === "bar") e.color = s.bar ?? s.highlight;
  }
  return d;
}
