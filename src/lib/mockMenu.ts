// Лише для перегляду в браузері (?mock або демо-збірка): спрощена копія того, що робить
// Rust-крейт dvdino-menu — розставляє елементи, малює меню на полотні й перевіряє його.
// У програмі меню завжди малює Rust; тут — наближення, щоб можна було клацати редактор.
import type { MenuItem, MenuPage, MenuPreview, PageKind, Problem, Target } from "./api";
import type { Doc, RustEl } from "./menuDesign";

const W = 720;
const H = 540;
const SAFE = { x: 72, y: 54, w: 576, h: 432 };
const ASC = 1.066;
const DESC = 0.3;
const CAP = 0.72;

const FONT: Record<string, string> = {
  manropeXbold: '800 {s}px "Manrope Variable", Manrope, sans-serif',
  manrope: '700 {s}px "Manrope Variable", Manrope, sans-serif',
  inter: "700 {s}px Inter, Arial, sans-serif",
  serif: '700 {s}px "Liberation Serif", "Times New Roman", serif',
  mono: '700 {s}px "DejaVu Sans Mono", Consolas, monospace',
};
// "fam:<назва>" — свій шрифт (встановлений у системі або доданий файлом), шукається за назвою.
const fontCss = (f: string, s: number) =>
  f.startsWith("fam:") ? `${s}px "${f.slice(4)}", "Manrope Variable", Manrope, sans-serif` : (FONT[f] ?? FONT.manrope).replace("{s}", String(s));

let ctx: CanvasRenderingContext2D | null = null;
function c2d() {
  if (!ctx) {
    const c = document.createElement("canvas");
    c.width = W * 2;
    c.height = H * 2;
    ctx = c.getContext("2d")!;
  }
  return ctx;
}
function measure(font: string, size: number, spacing: number, s: string) {
  const g = c2d();
  g.font = fontCss(font, size);
  return g.measureText(s).width + spacing * Math.max(0, [...s].length - 1);
}

type Item = MenuItem & {
  font: string;
  size: number;
  spacing: number;
  color: string;
  textX: number;
  baseline: number;
  icon: string;
  right?: { s: string; x: number };
  thumb?: { video: number; at: number; x: number; y: number; w: number; h: number; frame: string; picture: string | null };
};

const pad = (s: number) => (s * 20) / 26;
const plateH = (s: number) => (s * 44) / 26;
const iconW = (i: string, s: number) => (i === "play" ? s * 1.15 : i === "left" || i === "right" ? s * 1.02 : 0);

function place(el: RustEl, text: string): Item {
  const font = el.fontFile ? `fam:${el.fontName ?? "Manrope"}` : el.font;
  el = { ...el, font: font as RustEl["font"] };
  const size = Math.min(160, Math.max(6, el.size));
  const t = el.kind === "bar" ? "" : text.trim();
  const tw = measure(el.font, size, el.spacing, t);
  const iw = iconW(el.icon, size);
  let w: number, h: number, inner: number, base: number;
  if (el.kind === "text") [w, h, inner, base] = [tw + iw, (ASC + DESC) * size, 0, ASC * size];
  else if (el.kind === "button") {
    h = plateH(size);
    [w, inner, base] = [tw + iw + 2 * pad(size), pad(size), h / 2 + (CAP * size) / 2];
  } else [w, h, inner, base] = [Math.min(W, Math.max(4, el.size)), 5, 0, 0];
  const x = el.align === "center" ? el.x - w / 2 : el.align === "right" ? el.x - w : el.x;
  const lead = el.icon === "play" || el.icon === "left" ? iw : 0;
  return {
    el: el.id,
    role: el.role ?? null,
    kind: el.kind === "text" ? "text" : el.kind === "button" ? "button" : "bar",
    x,
    y: el.y,
    w,
    h,
    label: t,
    button: null,
    target: null,
    font: el.font,
    size,
    spacing: el.spacing,
    color: el.color,
    textX: x + inner + lead,
    baseline: el.y + base,
    icon: el.icon,
  };
}

const hms = (t: number) => {
  const s = Math.max(0, Math.round(t));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return (h ? `${h}:${String(m).padStart(2, "0")}` : String(m)) + ":" + String(s % 60).padStart(2, "0");
};

type Page = {
  key: string;
  name: string;
  kind: PageKind;
  bg: Doc["screens"][number]["bg"];
  items: Item[];
};

function textGrid(r: { x: number; y: number; w: number; h: number }, labels: string[], targets: Target[]): Item[] {
  const n = Math.max(1, labels.length);
  const cols = n > 6 ? 2 : 1;
  const rows = Math.ceil(n / cols);
  const step = Math.min(58, r.h / rows);
  const size = Math.min(26, Math.max(12, (step * 26) / 58));
  const colw = r.w / cols;
  return labels.map((l, i) => {
    const it = place(
      {
        id: "",
        kind: "button",
        text: l,
        x: r.x + Math.floor(i / rows) * colw,
        y: r.y + (i % rows) * step,
        size,
        font: "manrope",
        color: "#FFFFFF",
        align: "left",
        action: { type: "none" },
        icon: "none",
        spacing: 0,
      },
      l,
    );
    return { ...it, el: null, target: targets[i] };
  });
}

type Cell = { video: number; at: number; picture: string | null; label: string; right: string | null; target: Target };
const thumbTime = (at: number, d: number) => (d > at + 4 ? at + 2 : at);

// Як у Rust (thumb_grid): кадри купкою посередині сітки або на своїх місцях (slots).
function thumbGrid(t: Doc["chapters"], per: number, cellsIn: Cell[], slots: (Doc["chapters"]["slots"] & object) | undefined, id: string): Item[] {
  const r = t.grid;
  const frame = t.frame ?? "rounded";
  const [cols, rows] = per === 4 ? [2, 2] : per === 6 ? [3, 2] : [3, 3];
  const lsOf = (w: number) => Math.min(22, Math.max(11, (w / 144) * 16));
  let tw = (r.w - 20 * (cols - 1)) / cols;
  let th = tw * 0.75;
  let ls = lsOf(tw);
  const avail = (r.h - 12 * (rows - 1)) / rows;
  if (th + ls * 1.75 > avail)
    for (let k = 0; k < 4; k++) {
      th = Math.max(20, avail - ls * 1.75);
      tw = th / 0.75;
      ls = lsOf(tw);
    }
  const ch_ = th + ls * 1.75;
  const gx = cols > 1 ? Math.min(28, Math.max(0, (r.w - tw * cols) / (cols - 1))) : 0;
  const gy = rows > 1 ? Math.min(18, Math.max(0, (r.h - ch_ * rows) / (rows - 1))) : 0;
  const x0 = r.x + Math.max(0, (r.w - (tw * cols + gx * (cols - 1))) / 2);
  const y0 = r.y + Math.max(0, (r.h - (ch_ * rows + gy * (rows - 1))) / 2);
  const pad = frame === "photo" ? 5 : 0;
  return cellsIn.map((c, k) => {
    const slot = slots?.[k];
    const [x, y, w, h, l] =
      slot && slot.w >= 20
        ? [r.x + slot.x, r.y + slot.y, slot.w, slot.w * 0.75, lsOf(slot.w)]
        : [x0 + (k % cols) * (tw + gx), y0 + Math.floor(k / cols) * (ch_ + gy), tw, th, ls];
    const rw = c.right ? measure("manrope", l, 0, c.right) : 0;
    // Без часу праворуч (лише назва) підпис стоїть по центру під кадром.
    const textX = c.right ? x : x + Math.max(0, w - measure("manrope", l, 0, c.label)) / 2;
    return {
      el: `${id}:${k}`,
      role: null,
      kind: "thumb",
      x: x - 6 - pad,
      y: y - 6 - pad,
      w: w + 12 + 2 * pad,
      h: h + l * 1.75 + 8 + 2 * pad,
      label: c.label,
      button: null,
      target: c.target,
      font: "manrope",
      size: l,
      spacing: 0,
      color: "#FFFFFF",
      textX,
      baseline: y + h + l * 1.45 + pad,
      icon: "none",
      right: c.right ? { s: c.right, x: x + w - rw } : undefined,
      thumb: { video: c.video, at: c.at, x, y, w, h, frame, picture: c.picture },
    } as Item;
  });
}

// Як у Rust (picture_video / picture_button): кнопка відео як кадр-превʼю з підписом під ним.
function pictureVideo(doc: Doc, e: RustEl): number | null {
  if (e.kind !== "button" || !e.picture) return null;
  const v = e.action.type === "play" ? e.action.video : e.action.type === "chapters" ? e.action.video : null;
  return v !== null && v < doc.videos.length ? v : null;
}
function pictureButton(e: RustEl, vr: Doc["videos"][number], v: number): Item {
  const it = place(e, e.text);
  const tw = e.pictureW && e.pictureW >= 40 ? Math.min(W, e.pictureW) : 180;
  const th = tw * 0.75;
  const x = e.align === "center" ? e.x - tw / 2 : e.align === "right" ? e.x - tw : e.x;
  const frame = e.frame === "oval" ? "circle" : (e.frame ?? "rounded");
  const pad = frame === "photo" ? 5 : 0;
  const lw = measure(it.font, it.size, it.spacing, it.label);
  return {
    ...it,
    kind: "thumb",
    icon: "none",
    x: x - 6 - pad,
    y: e.y - 6 - pad,
    w: tw + 12 + 2 * pad,
    h: th + (it.label ? it.size * 1.75 : 0) + 8 + 2 * pad,
    textX: x + (tw - lw) / 2,
    baseline: e.y + th + pad + it.size * 1.45,
    thumb: { video: v, at: vr.thumbAt ?? thumbTime(vr.duration * 0.1, vr.duration), x, y: e.y, w: tw, h: th, frame, picture: vr.picture || null },
  } as Item;
}

function expand(doc: Doc): Page[] {
  const pages: Page[] = [];
  const screens = new Map(doc.screens.map((s, i) => [s.id, i]));
  let next = doc.screens.length;
  const withCh = doc.chapterMenus
    ? doc.videos
        .map((v, i) => [v, i] as const)
        .filter(([v]) => v.chapters.length >= 2)
        .map(([, i]) => i)
    : [];
  const picker = withCh.length >= 2 ? next++ : null;
  const per = doc.chapters.perPage <= 4 ? 4 : doc.chapters.perPage <= 6 ? 6 : 9;
  const first = new Map<number, [number, number]>();
  for (const v of withCh) {
    const n = Math.ceil(doc.videos[v].chapters.length / per);
    first.set(v, [next, n]);
    next += n;
  }
  const resolve = (a: RustEl["action"], onMain: boolean): Target | null => {
    switch (a.type) {
      case "playAll":
        return doc.videos.length ? { type: "playAll" } : null;
      case "play":
        return a.video < doc.videos.length ? { type: "play", video: a.video } : null;
      case "chapters":
        if (a.video !== null) return first.has(a.video) ? { type: "page", page: first.get(a.video)![0] } : null;
        if (picker !== null) return { type: "page", page: picker };
        return withCh.length ? { type: "page", page: first.get(withCh[0])![0] } : null;
      case "menu":
        return screens.has(a.screen) ? { type: "page", page: screens.get(a.screen)! } : null;
      case "back":
        return onMain ? null : { type: "page", page: 0 };
      default:
        return null;
    }
  };
  doc.screens.forEach((s, si) =>
    pages.push({
      key: `s:${s.id}`,
      name: s.name,
      kind: { type: "screen", screen: si },
      bg: s.bg,
      items: s.elements.map((e) => ({
        ...(pictureVideo(doc, e) !== null ? pictureButton(e, doc.videos[pictureVideo(doc, e)!], pictureVideo(doc, e)!) : place(e, e.text)),
        target: e.kind === "button" ? resolve(e.action, si === 0) : null,
      })),
    }),
  );
  const t = doc.chapters;
  const tpl = (title: string, sub: string, prev: number | null, nxt: number | null) => {
    const out: Item[] = [];
    for (const e of t.elements) {
      if (e.role === "title") out.push(place(e, title));
      else if (e.role === "subtitle") out.push(place(e, sub));
      else if (e.role === "back") out.push({ ...place(e, e.text), target: { type: "page", page: 0 } });
      else if (e.role === "next") {
        if (nxt !== null)
          out.push({
            ...place(e, e.text),
            target: { type: "page", page: nxt },
          });
      } else if (e.role === "prev") {
        if (prev !== null)
          out.push({
            ...place(e, e.text),
            target: { type: "page", page: prev },
          });
      } else
        out.push({
          ...place(e, e.text),
          target: e.kind === "button" ? resolve(e.action, false) : null,
        });
    }
    return out;
  };
  const gridItem = (): Item => ({
    ...place({ ...t.elements[0], id: "grid", kind: "bar", size: 1 }, ""),
    el: "grid",
    kind: "grid",
    ...t.grid,
  });
  if (picker !== null) {
    const items = t.pickerPictures
      ? thumbGrid(
          t,
          Math.min(9, Math.max(4, withCh.length)),
          withCh.map((v) => {
            const vr = doc.videos[v];
            return {
              video: v,
              at: vr.thumbAt ?? thumbTime(vr.duration * 0.1, vr.duration),
              picture: vr.picture || null,
              label: vr.label,
              right: null,
              target: { type: "page", page: first.get(v)![0] } as Target,
            };
          }),
          t.pickerSlots,
          "pslot",
        )
      : textGrid(
          t.grid,
          withCh.map((v) => doc.videos[v].label),
          withCh.map((v) => ({ type: "page", page: first.get(v)![0] })),
        );
    items.push(gridItem(), ...tpl(t.pickerTitle, "CHOOSE A VIDEO", null, null));
    pages.push({
      key: "picker",
      name: t.pickerTitle,
      kind: { type: "picker" },
      bg: t.bg,
      items,
    });
  }
  for (const v of withCh) {
    const [f, n] = first.get(v)!;
    const vid = doc.videos[v];
    for (let p = 0; p < n; p++) {
      const slice = vid.chapters.map((c, i) => [i, c] as const).slice(p * per, p * per + per);
      const names = t.labels === "names";
      const items = t.pictures
        ? thumbGrid(
            t,
            per,
            slice.map(([i, c]) => ({
              video: v,
              at: c.thumbAt ?? thumbTime(c.at, vid.duration),
              picture: c.picture || null,
              label: names && c.name.trim() ? c.name.trim() : `Chapter ${i + 1}`,
              // Із назвами — лише назва, без часу.
              right: names ? null : hms(c.at),
              target: { type: "chapter", video: v, chapter: i } as Target,
            })),
            t.slots,
            "slot",
          )
        : textGrid(
            t.grid,
            slice.map(([i, c]) => (names ? c.name.trim() || `Chapter ${i + 1}` : `Chapter ${i + 1} · ${hms(c.at)}`)),
            slice.map(([i]) => ({ type: "chapter", video: v, chapter: i })),
          );
      items.push(
        gridItem(),
        ...tpl(vid.label, n > 1 ? `CHAPTERS · PAGE ${p + 1} OF ${n}` : "CHAPTERS", p > 0 ? f + p - 1 : null, p + 1 < n ? f + p + 1 : null),
      );
      pages.push({
        key: `c:${v}:${p}`,
        name: n > 1 ? `${vid.label} · ${p + 1}/${n}` : vid.label,
        kind: { type: "chapters", video: v, page: p, pages: n },
        bg: t.bg,
        items,
      });
    }
  }
  return pages;
}

function nav(r: { x: number; y: number; w: number; h: number }[]): [number, number, number, number][] {
  const c = (i: number) => [r[i].x + r[i].w / 2, r[i].y + r[i].h / 2];
  const gap = (a0: number, a1: number, b0: number, b1: number) => Math.max(0, b0 - a1, a0 - b1);
  return r.map((a, i) => {
    const [cx, cy] = c(i);
    const out: [number, number, number, number] = [i, i, i, i];
    for (let d = 0; d < 4; d++) {
      let best: [number, number] | null = null;
      r.forEach((b, j) => {
        if (j === i) return;
        const [jx, jy] = c(j);
        const [ok, main, side] =
          d === 0
            ? [jy < cy - 2, Math.max(0, a.y - (b.y + b.h)), gap(a.x, a.x + a.w, b.x, b.x + b.w)]
            : d === 1
              ? [jy > cy + 2, Math.max(0, b.y - (a.y + a.h)), gap(a.x, a.x + a.w, b.x, b.x + b.w)]
              : d === 2
                ? [jx < a.x, Math.max(0, a.x - (b.x + b.w)), gap(a.y, a.y + a.h, b.y, b.y + b.h)]
                : [jx > a.x + a.w, Math.max(0, b.x - (a.x + a.w)), gap(a.y, a.y + a.h, b.y, b.y + b.h)];
        if (!ok || (d >= 2 && side > 0.5 * Math.max(a.h, b.h))) return;
        const score = main + 3 * side + 0.01 * (Math.abs(jx - cx) + Math.abs(jy - cy));
        if (!best || score < best[0]) best = [score, j];
      });
      if (best) out[d] = (best as [number, number])[1];
      else if (d < 2 && r.length > 1) {
        let w: [number, number, number] | null = null;
        r.forEach((_, j) => {
          if (j === i) return;
          const [jx, jy] = c(j);
          const far = d === 0 ? jy : -jy;
          const side = Math.abs(jx - cx);
          if (!w || far > w[0] + 2 || (Math.abs(far - w[0]) <= 2 && side < w[1])) w = [far, side, j];
        });
        if (w) out[d] = (w as [number, number, number])[2];
      }
    }
    return out;
  });
}

const PRESET: Record<string, [string, string, string, number, number, number]> = {
  night: ["#0B0C0E", "#101614", "174,255,0", 0.86, 0.92, 0.22],
  graphite: ["#2E2E35", "#141416", "255,255,255", 0.15, 0.1, 0.07],
  ocean: ["#0B3A5E", "#06121F", "61,217,255", 0.85, 0.9, 0.16],
  forest: ["#0F3B2B", "#07140F", "46,230,166", 0.85, 0.9, 0.14],
  plum: ["#3B1442", "#120616", "255,107,213", 0.85, 0.9, 0.13],
};
const THUMBS = [
  ["#7FB7E6", "#2E6E8E"],
  ["#B9D2E8", "#3B5A3A"],
  ["#2B1F4A", "#6A2E5E"],
  ["#D9E8C4", "#2F4A26"],
  ["#F59E6B", "#3A2440"],
  ["#7A3E2A", "#2A140E"],
];

function framePath(g: CanvasRenderingContext2D, frame: string, x: number, y: number, w: number, h: number, grow: number) {
  [x, y, w, h] = [x - grow, y - grow, w + 2 * grow, h + 2 * grow];
  if (frame === "circle" || frame === "oval") {
    g.beginPath();
    g.arc(x + w / 2, y + h / 2, Math.max(2, Math.min(w, h)) / 2, 0, Math.PI * 2);
  } else rr(g, x, y, w, h, frame === "square" ? (grow ? 2 : 0) : frame === "photo" ? 2 + grow * 0.4 : 6 + grow);
}

function rr(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  g.beginPath();
  g.roundRect(x, y, w, h, Math.min(r, w / 2, h / 2));
}

function drawLabel(g: CanvasRenderingContext2D, it: Item, color: string) {
  g.fillStyle = color;
  g.strokeStyle = color;
  g.font = fontCss(it.font, it.size);
  (g as CanvasRenderingContext2D & { letterSpacing?: string }).letterSpacing = `${it.spacing}px`;
  const cy = it.baseline - (CAP * it.size) / 2;
  if (it.icon === "play") {
    const x = it.textX - it.size * 1.15;
    g.beginPath();
    g.moveTo(x, it.baseline - it.size * 0.74);
    g.lineTo(x + it.size * 0.65, it.baseline - it.size * 0.37);
    g.lineTo(x, it.baseline);
    g.fill();
  }
  if (it.icon === "left" || it.icon === "right") {
    const a = it.size * 0.62;
    const x = it.icon === "left" ? it.textX - it.size * 1.02 : it.textX + measure(it.font, it.size, it.spacing, it.label) + it.size * 0.4;
    g.lineWidth = Math.max(1.5, it.size * 0.11);
    g.lineCap = "round";
    g.lineJoin = "round";
    g.beginPath();
    if (it.icon === "left") {
      g.moveTo(x + a, cy);
      g.lineTo(x, cy);
      g.moveTo(x + a * 0.45, cy - a * 0.42);
      g.lineTo(x, cy);
      g.lineTo(x + a * 0.45, cy + a * 0.42);
    } else {
      g.moveTo(x, cy);
      g.lineTo(x + a, cy);
      g.moveTo(x + a * 0.55, cy - a * 0.42);
      g.lineTo(x + a, cy);
      g.lineTo(x + a * 0.55, cy + a * 0.42);
    }
    g.stroke();
  }
  g.fillText(it.label, it.textX, it.baseline);
  if (it.right) g.fillText(it.right.s, it.right.x, it.baseline);
  (g as CanvasRenderingContext2D & { letterSpacing?: string }).letterSpacing = "0px";
}

function draw(page: Page, buttons: Item[], doc: Doc, selected: number | null, pressed: boolean): string {
  const g = c2d();
  g.setTransform(2, 0, 0, 2, 0, 0);
  const [a, b, glow, gx, gy, ga] = PRESET[page.bg.preset] ?? PRESET.night;
  const lin = page.bg.preset === "night" ? g.createLinearGradient(0, 0, W, H) : g.createLinearGradient(0, 0, 0, H);
  lin.addColorStop(0, a);
  lin.addColorStop(1, b);
  g.fillStyle = lin;
  g.fillRect(0, 0, W, H);
  const rad = g.createRadialGradient(gx * W, gy * H, 0, gx * W, gy * H, 558);
  rad.addColorStop(0, `rgba(${glow},${ga})`);
  rad.addColorStop(0.55, `rgba(${glow},${ga * 0.28})`);
  rad.addColorStop(1, `rgba(${glow},0)`);
  g.fillStyle = rad;
  g.fillRect(0, 0, W, H);
  if (page.bg.preset === "night" && !page.bg.picture) {
    g.lineWidth = 2;
    g.strokeStyle = "rgba(174,255,0,.07)";
    for (const r of [150, 60]) {
      g.beginPath();
      g.arc(610, 300, r, 0, Math.PI * 2);
      g.stroke();
    }
    g.lineWidth = 30;
    g.strokeStyle = "rgba(255,255,255,.04)";
    g.beginPath();
    g.arc(610, 300, 105, 0, Math.PI * 2);
    g.stroke();
  }
  if (!page.bg.picture && page.bg.color) {
    g.fillStyle = page.bg.color;
    g.fillRect(0, 0, W, H);
  }
  if (page.bg.picture) {
    const img = pictures.get(page.bg.picture);
    if (img && img.naturalWidth) {
      // Як у програмі: заповнити кадр, зайве обрізати.
      const k = Math.max(W / img.naturalWidth, H / img.naturalHeight);
      const w = img.naturalWidth * k;
      const h = img.naturalHeight * k;
      g.drawImage(img, (W - w) / 2, (H - h) / 2, w, h);
    } else {
      g.fillStyle = "#3A3A40";
      g.fillRect(0, 0, W, H);
    }
  }
  if (page.bg.dim > 0) {
    g.fillStyle = `rgba(0,0,0,${Math.min(80, page.bg.dim) / 100})`;
    g.fillRect(0, 0, W, H);
  }
  for (const it of page.items) {
    if (it.kind === "grid") continue;
    if (it.kind === "bar") {
      g.fillStyle = it.color;
      rr(g, it.x, it.y, it.w, it.h, 2.5);
      g.fill();
      continue;
    }
    if (it.thumb) {
      const t = it.thumb;
      if (t.frame === "photo") {
        g.fillStyle = "#FFFFFF";
        rr(g, t.x - 5, t.y - 5, t.w + 10, t.h + 10, 3);
        g.fill();
      }
      g.save();
      framePath(g, t.frame, t.x, t.y, t.w, t.h, 0);
      g.clip();
      const img = t.picture ? pictures.get(t.picture) : null;
      if (img && img.naturalWidth) {
        const k = Math.max(t.w / img.naturalWidth, t.h / img.naturalHeight);
        g.drawImage(img, t.x + (t.w - img.naturalWidth * k) / 2, t.y + (t.h - img.naturalHeight * k) / 2, img.naturalWidth * k, img.naturalHeight * k);
      } else {
        // У браузері кадрів із відео немає: кольорова заглушка, різна для різних моментів.
        const [c1, c2] = THUMBS[(t.video * 3 + Math.round(t.at / 7)) % THUMBS.length];
        const lg = g.createLinearGradient(0, t.y, 0, t.y + t.h);
        lg.addColorStop(0, c1);
        lg.addColorStop(1, c2);
        g.fillStyle = lg;
        g.fillRect(t.x, t.y, t.w, t.h);
      }
      g.restore();
    }
    drawLabel(g, it, it.color);
  }
  const hl = doc.highlight;
  const fill = pressed ? (hl.toUpperCase() === "#FFFFFF" ? "#AEFF00" : "#FFFFFF") : hl;
  const b0 = selected !== null ? buttons[selected] : null;
  if (b0) {
    if (b0.thumb) {
      const t = b0.thumb;
      g.lineWidth = 4;
      g.strokeStyle = fill;
      framePath(g, t.frame, t.x, t.y, t.w, t.h, t.frame === "photo" ? 10 : 5);
      g.stroke();
      drawLabel(g, b0, fill);
    } else if (doc.look === "plate") {
      g.fillStyle = fill;
      rr(g, b0.x, b0.y, b0.w, b0.h, b0.h / 2);
      g.fill();
      drawLabel(g, b0, "#0F1A00");
    } else if (doc.look === "outline") {
      g.lineWidth = 3;
      g.strokeStyle = fill;
      rr(g, b0.x + 1.5, b0.y + 1.5, b0.w - 3, b0.h - 3, (b0.h - 3) / 2);
      g.stroke();
      drawLabel(g, b0, fill);
    } else drawLabel(g, b0, fill);
  }
  return g.canvas.toDataURL("image/png");
}

function check(pages: Page[]): Problem[] {
  const out: Problem[] = [];
  for (const p of pages) {
    const add = (kind: Problem["kind"], el: string | null, label: string, blocks: boolean) =>
      out.push({ kind, page: p.key, pageName: p.name, el, label, blocks });
    const bs = p.items.filter((i) => i.kind === "button" || i.kind === "thumb");
    if (!bs.length) add("noButtons", null, "", true);
    if (bs.length > 24) add("tooManyButtons", null, String(bs.length), true);
    for (const it of p.items) {
      if (it.kind === "grid") continue;
      if ((it.kind === "button" || it.kind === "thumb") && !it.target) add("noAction", it.el, it.label, true);
      const r = it.thumb
        ? {
            x: it.thumb.x,
            y: it.thumb.y,
            w: it.thumb.w,
            h: it.y + it.h - 8 - it.thumb.y,
          }
        : it;
      if (r.x < SAFE.x - 0.5 || r.y < SAFE.y - 0.5 || r.x + r.w > SAFE.x + SAFE.w + 0.5 || r.y + r.h > SAFE.y + SAFE.h + 0.5)
        add("outsideSafe", it.el, it.label, false);
    }
    bs.forEach((a, i) =>
      bs.slice(i + 1).forEach((b) => {
        if (a.x < b.x + b.w - 1 && b.x < a.x + a.w - 1 && a.y < b.y + b.h - 1 && b.y < a.y + a.h - 1)
          add("overlap", b.el ?? a.el, `${a.label} / ${b.label}`, true);
      }),
    );
  }
  return out;
}

const pictures = new Map<string, HTMLImageElement>();
function loadPicture(src: string): Promise<void> {
  if (pictures.has(src)) return Promise.resolve();
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = img.onerror = () => resolve();
    img.src = src;
    pictures.set(src, img);
  });
}

export async function mockPreview(doc: Doc, key: string, selected: number | null, pressed: boolean): Promise<MenuPreview> {
  await document.fonts?.ready;
  const pages = expand(doc);
  const prefix = key.startsWith("c:") ? key.slice(0, key.lastIndexOf(":") + 1) : null;
  const idx = Math.max(
    0,
    pages.findIndex((p) => p.key === key) >= 0 ? pages.findIndex((p) => p.key === key) : prefix ? pages.findIndex((p) => p.key.startsWith(prefix)) : 0,
  );
  const p = pages[idx];
  if (typeof Image !== "undefined") {
    const pics = [p.bg.picture, ...p.items.map((i) => i.thumb?.picture)].filter((x): x is string => !!x);
    await Promise.all(pics.map(loadPicture));
  }
  const buttons: number[] = [];
  p.items.forEach((it, i) => {
    if (it.kind === "button" || it.kind === "thumb") {
      it.button = buttons.length;
      buttons.push(i);
    }
  });
  const bItems = buttons.map((i) => p.items[i]);
  const page: MenuPage = {
    key: p.key,
    name: p.name,
    kind: p.kind,
    items: p.items,
    buttons,
    nav: nav(bItems),
  };
  return {
    png: draw(p, bItems, doc, selected !== null && selected < bItems.length ? selected : null, pressed),
    page,
    pages: pages.map((x) => ({ key: x.key, name: x.name, kind: x.kind })),
    problems: check(pages),
  };
}
