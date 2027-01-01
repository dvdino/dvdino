// Етап 4: повний редактор меню. Полотно показує той самий малюнок, що піде на диск
// (його малює Rust-частина); поверх нього — рамки елементів, які можна тягнути й масштабувати.
// Під час перетягування малюнок перемальовується наживо, тож елемент видно, поки його рухаєш.
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { t } from "../i18n";
import { inApp, listFonts, menuPreview, type InstalledFont, type MenuItem, type MenuPreview, type MenuRequest, type Problem } from "../lib/api";
import { pickFontFile, pickImage, pickMenuPicture, pickMenuVideo, setChapterMarks, setChapterNames, setChapterThumb, setMenuThumb } from "../lib/actions";
import { ANIMS, composeFrame, isLightPreset, PRESET_CSS, type Anim } from "../lib/motion";
import { applyTemplate, TEMPLATES, type TemplateKey } from "../lib/templates";
import {
  canUndo,
  editDesign,
  HIGHLIGHTS,
  menuDesign,
  menuSpec,
  PRESETS,
  readyVideos,
  stripExt,
  undoDesign,
  update,
  useStore,
  videoLabel,
  type Video,
} from "../lib/store";
import {
  FONTS,
  fmtTime,
  H,
  MAX_SCREENS,
  newEl,
  newScreen,
  parseTime,
  SAFE,
  TEXT_COLORS,
  videoMarks,
  videosWithoutButton,
  W,
  bgMoving,
  type Act,
  type Align,
  type Bg,
  type El,
  type Icon,
  type Frame,
  type Look,
  type MenuDesign,
  type ThumbSrc,
} from "../lib/menuDesign";
import type { View } from "../components/Sidebar";
import { Status } from "../components/Status";
import { ColorPicker } from "../components/ColorPicker";
import { NumField } from "../components/NumField";
import { Select } from "../components/Select";
import { problemText } from "./menuText";
import { XIcon } from "../components/XIcon";

const e = t.pages.editor;

/** Мініатюри шаблонів (src/assets/templates, намальовані з превʼю етапу 5). */
const TEMPLATE_PICS = import.meta.glob<string>("../assets/templates/*.jpg", { eager: true, import: "default" });
const templatePic = (k: string) => TEMPLATE_PICS[`../assets/templates/${k}.jpg`];


type Box = { x: number; y: number; w: number; h: number };
type Corner = "tl" | "tr" | "bl" | "br";
type Drag = {
  /** Що тягнемо: один елемент або кілька вибраних (рамку сітки глав звуть "grid"). */
  ids: string[];
  mode: "move" | Corner;
  sx: number;
  sy: number;
  start: Record<string, Box>;
  /** Зсув під час руху (уже з прилипанням). */
  dx: number;
  dy: number;
  /** Новий прямокутник під час зміни розміру (лише для одного елемента). */
  rbox: Box | null;
  moved: boolean;
};
type Marquee = { x0: number; y0: number; x1: number; y1: number; add: boolean };
type GuideDrag = { axis: "v" | "h"; index: number | null; pos: number; out: boolean };
type AlignHow = "left" | "hcenter" | "right" | "top" | "vmiddle" | "bottom";

const pct = (b: Box) => ({
  left: `${(b.x / W) * 100}%`,
  top: `${(b.y / H) * 100}%`,
  width: `${(b.w / W) * 100}%`,
  height: `${(b.h / H) * 100}%`,
});
const fileName = (p: string) => (p.startsWith("blob:") ? p.slice(p.indexOf("#") + 1) : (p.split(/[\\/]/).pop() ?? p));
const anchorX = (al: Align, left: number, w: number) => (al === "center" ? left + w / 2 : al === "right" ? left + w : left);
const round = (v: number) => Math.round(v * 10) / 10;
const SNAP = 6;
const union = (bs: Box[]): Box => {
  const x = Math.min(...bs.map((b) => b.x));
  const y = Math.min(...bs.map((b) => b.y));
  return { x, y, w: Math.max(...bs.map((b) => b.x + b.w)) - x, h: Math.max(...bs.map((b) => b.y + b.h)) - y };
};
const NO_GUIDES = { v: [] as number[], h: [] as number[] };

function actValue(a: Act): string {
  switch (a.type) {
    case "play":
      return `play:${a.video}`;
    case "chapters":
      return `chapters:${a.video ?? ""}`;
    case "menu":
      return `menu:${a.screen}`;
    default:
      return a.type;
  }
}
function parseAct(v: string): Act {
  const [k, rest = ""] = v.split(/:(.*)/s);
  if (k === "play") return { type: "play", video: rest };
  if (k === "chapters") return { type: "chapters", video: rest || null };
  if (k === "menu") return { type: "menu", screen: rest };
  if (k === "playAll" || k === "back") return { type: k };
  return { type: "none" };
}

/** Список елементів, які зараз на полотні: екран або шаблон меню глав. */
function listIn(d: MenuDesign, screenId: string | null): El[] {
  const sc = screenId ? d.screens.find((x) => x.id === screenId) : null;
  return sc ? sc.elements : d.chapters.elements;
}

/** Ставить елемент (або рамку сітки) так, щоб його лівий верхній кут був у (x, y). */
/** Кнопка показується кадром-превʼю: її рамка на полотні ширша за кадр на 6 px (і на 5 px облямівки фото). */
function picMargin(el: El): number | null {
  const v = el.action.type === "play" ? el.action.video : el.action.type === "chapters" ? el.action.video : null;
  if (el.kind !== "button" || !el.picture || !v) return null;
  return 6 + (el.frame === "photo" ? 5 : 0);
}

// Значки інструментів: коли панель вузька, підписи ховаються, а значки лишаються (підпис — у підказці).
const ico = (d: string) => (
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <path d={d} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);
const TOOL_ICONS = {
  text: ico("M3 3.5h10M8 3.5v9.5M6 13h4"),
  button: ico("M4.5 4h7a3 3 0 0 1 0 8h-7a3 3 0 0 1 0-8ZM8 6v4M6 8h4"),
  undo: ico("M5.5 3.5 3 6l2.5 2.5M3 6h6.5a3.5 3.5 0 0 1 0 7H6"),
  snap: ico("M4 3v5a4 4 0 0 0 8 0V3M4 3h2.6v5a1.4 1.4 0 0 0 2.8 0V3H12M4 5.5h2.6M9.4 5.5H12"),
  safe: ico("M2.5 4.5v-2h2M11.5 2.5h2v2M13.5 11.5v2h-2M4.5 13.5h-2v-2M5.5 5.5h5v5h-5z"),
};

function placeIn(d: MenuDesign, screenId: string | null, id: string, x: number, y: number, w: number) {
  if (id.startsWith("slot:") || id.startsWith("pslot:")) {
    // Кадр глави чи відео: місце й ширина кадру відносно сітки (рамка кнопки ширша на 6 px з боків).
    const picker = id.startsWith("pslot:");
    const k = Number(id.slice(id.indexOf(":") + 1));
    const pad = d.chapters.frame === "photo" ? 5 : 0;
    const tw = Math.max(20, w - 12 - 2 * pad);
    const g = d.chapters.grid;
    const slots = [...((picker ? d.chapters.pickerSlots : d.chapters.slots) ?? [])];
    while (slots.length <= k) slots.push(null);
    slots[k] = { x: round(x + 6 + pad - g.x), y: round(y + 6 + pad - g.y), w: round(tw), h: round(tw * 0.75) };
    if (picker) d.chapters.pickerSlots = slots;
    else d.chapters.slots = slots;
    return;
  }
  if (id === "grid") {
    d.chapters.grid = { ...d.chapters.grid, x: round(x), y: round(y) };
    return;
  }
  const el = listIn(d, screenId).find((q) => q.id === id);
  if (!el) return;
  const m = picMargin(el);
  if (m !== null) {
    el.x = round(anchorX(el.align, x + m, w - 2 * m));
    el.y = round(y + m);
    return;
  }
  el.x = round(anchorX(el.align, x, w));
  el.y = round(y);
}

/** Задум із ще не відпущеним перетягуванням (для малювання наживо і для збереження). */
function applyDrag(design: MenuDesign, screenId: string | null, d: Drag): MenuDesign {
  const out = structuredClone(design);
  if (d.mode === "move") {
    for (const id of d.ids) {
      const b = d.start[id];
      if (b) placeIn(out, screenId, id, b.x + d.dx, b.y + d.dy, b.w);
    }
    return out;
  }
  const id = d.ids[0];
  const b = d.start[id];
  const n = d.rbox;
  if (!b || !n) return out;
  if (id === "grid") {
    out.chapters.grid = { x: round(n.x), y: round(n.y), w: round(n.w), h: round(n.h) };
    return out;
  }
  if (id.startsWith("slot:") || id.startsWith("pslot:")) {
    placeIn(out, screenId, id, n.x, n.y, n.w);
    return out;
  }
  const el = listIn(out, screenId).find((q) => q.id === id);
  if (!el) return out;
  const m = picMargin(el);
  if (m !== null) {
    // Кадр-превʼю: міняється ширина кадру, підпис лишається свого розміру.
    const tw = round(Math.min(400, Math.max(80, (el.pictureW || 180) * ((n.w - 2 * m) / (b.w - 2 * m)))));
    el.pictureW = tw;
    el.x = round(anchorX(el.align, n.x + m, tw));
    el.y = round(n.y + m);
    return out;
  }
  const k = el.kind === "bar" ? n.w / b.w : n.h / b.h;
  el.size = round(Math.min(el.kind === "bar" ? 576 : 140, Math.max(el.kind === "bar" ? 4 : 8, el.size * k)));
  el.x = round(anchorX(el.align, n.x, n.w));
  el.y = round(n.y);
  return out;
}

export function MenuPage({ onGo }: { onGo: (v: View) => void }) {
  const s = useStore((x) => x);
  const app = inApp();
  const design = menuDesign(s);
  const videos = readyVideos(s);

  const [tab, setTab] = useState("s:main");
  const [selIds, setSelIds] = useState<string[]>([]);
  const [remote, setRemote] = useState(false);
  const [rsel, setRsel] = useState(0);
  const [pressed, setPressed] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [pv, setPv] = useState<MenuPreview | null>(null);
  // Перегляд рухомого меню: чи грає петля і де ми в ній (секунди).
  const [playing, setPlaying] = useState(false);
  const [loopT, setLoopT] = useState(0);
  const [err, setErr] = useState<string | null>(null);
  const [snap, setSnap] = useState(true);
  const [safe, setSafe] = useState(true);
  const [dd, setDd] = useState(false);
  const [help, setHelp] = useState(false);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [marq, setMarq] = useState<Marquee | null>(null);
  const [gdrag, setGdrag] = useState<GuideDrag | null>(null);
  const [snapLines, setSnapLines] = useState<{ v: number[]; h: number[] }>(NO_GUIDES);
  const [alignTo, setAlignTo] = useState<"sel" | "frame">("sel");
  const [tabDrag, setTabDrag] = useState<{ key: string; order: string[]; sx: number; moved: boolean; px: number; grab: number; w: number; label: string } | null>(null);
  const [fileDrag, setFileDrag] = useState<{ video: Video; x: number; y: number } | null>(null);
  // Напис, який зараз редагують прямо на макеті (подвійний клік).
  const [inline, setInline] = useState<{ id: string; text: string } | null>(null);
  const cv = useRef<HTMLDivElement>(null);
  const tabEls = useRef(new Map<string, HTMLElement>());
  const dragged = useRef(false);

  const sel = selIds.length === 1 ? selIds[0] : null;
  const setSel = (id: string | null) => setSelIds(id ? [id] : []);

  // Що зараз відкрито: екран чи шаблон меню глав (сторінки глав і меню вибору відео).
  const screen = tab.startsWith("s:") ? (design.screens.find((x) => `s:${x.id}` === tab) ?? design.screens[0]) : null;
  const screenId = screen?.id ?? null;
  const els: El[] = screen ? screen.elements : design.chapters.elements;
  const selEl = els.find((x) => x.id === sel) ?? null;
  const page = pv?.page ?? null;
  const guides = design.guides ?? NO_GUIDES;

  const items = page?.items ?? [];
  const selBtn = remote ? rsel : (items.find((i) => i.el !== null && selIds.includes(i.el) && i.button !== null)?.button ?? 0);

  // Під час перетягування малюємо задум із новим місцем чи розміром, ще не зберігаючи його.
  const draft = drag?.moved ? applyDrag(design, screenId, drag) : null;
  const spec = menuSpec(draft ? { ...s, menuDesign: draft } : s);
  const key = JSON.stringify(spec);

  // Малюнок: одночасно лише один запит, а коли він повертається — беремо найновіший задум.
  const want = useRef<{ spec: MenuRequest; tab: string; sel: number; pressed: boolean; draft: boolean } | null>(null);
  const busy = useRef(false);
  const pump = useCallback(() => {
    if (busy.current || !want.current) return;
    const w = want.current;
    want.current = null;
    busy.current = true;
    menuPreview(w.spec, w.tab, w.sel, w.pressed)
      .then((r) => {
        setPv(r);
        setErr(null);
        if (!w.draft) {
          if (r.page.key !== w.tab) setTab(r.page.key);
          const bad = r.problems.find((p) => p.blocks);
          update({ menuStatus: { pages: r.pages.length, blocking: bad ? problemText(bad) : null, movingSecs: r.movingSecs ?? 0 } });
        }
      })
      .catch((x) => setErr(String(x)))
      .finally(() => {
        busy.current = false;
        pump();
      });
  }, []);
  useEffect(() => {
    if (!spec) {
      setPv(null);
      return;
    }
    want.current = { spec, tab, sel: selBtn, pressed, draft: !!draft };
    pump();
  }, [key, tab, selBtn, pressed]);

  // ── Зміни задуму ──────────────────────────────────────
  const editEls = (fn: (list: El[]) => El[] | void, record = true) =>
    editDesign((d) => {
      const sc = screen ? d.screens.find((x) => x.id === screen.id) : null;
      const list = sc ? sc.elements : d.chapters.elements;
      const r = fn(list);
      if (r) {
        if (sc) sc.elements = r;
        else d.chapters.elements = r;
      }
      return d;
    }, record);
  const editEl = (id: string, fn: (el: El) => void, record = true) =>
    editEls((list) => {
      const x = list.find((q) => q.id === id);
      if (x) fn(x);
    }, record);
  const editBg = (fn: (bg: Bg) => void, record = true) =>
    editDesign((d) => {
      const sc = screen ? d.screens.find((x) => x.id === screen.id) : null;
      fn(sc ? sc.bg : d.chapters.bg);
      return d;
    }, record);

  const add = (kind: "text" | "button") => {
    const el = newEl(kind, kind === "button" ? { text: e.newButton, y: 300 } : { text: e.newText, y: 240 });
    editEls((list) => {
      list.push(el);
    });
    setSel(el.id);
  };
  const duplicate = (id: string) => {
    const src = els.find((x) => x.id === id);
    if (!src || src.role) return;
    const copy: El = { ...structuredClone(src), id: Math.random().toString(36).slice(2, 9), x: src.x + 12, y: src.y + 12 };
    editEls((list) => {
      list.push(copy);
    });
    setSel(copy.id);
  };
  const removeEls = (ids: string[]) => {
    const gone = new Set(ids.filter((id) => els.some((q) => q.id === id && !q.role)));
    if (!gone.size) return;
    editEls((list) => list.filter((q) => !gone.has(q.id)));
    setSelIds([]);
  };

  // ── Сторінки й вкладки ────────────────────────────────
  const pages = pv?.pages ?? [];
  const hasPicker = pages.some((p) => p.kind.type === "picker");
  const chapterVideos = useMemo(() => {
    const seen = new Map<number, number>();
    for (const p of pages) if (p.kind.type === "chapters") seen.set(p.kind.video, p.kind.pages);
    return [...seen.entries()].map(([video, count]) => ({ video, count }));
  }, [pages]);
  const curChapter = tab.startsWith("c:") ? { video: Number(tab.split(":")[1]), page: Number(tab.split(":")[2]) } : null;
  const chapterCount = curChapter ? (chapterVideos.find((c) => c.video === curChapter.video)?.count ?? 1) : 0;
  const [lastVideo, setLastVideo] = useState(0);
  const labelOf = (i: number) => (videos[i] ? videoLabel(videos[i]).trim() || stripExt(videos[i].name) : `Video ${i + 1}`);

  const go = (k: string) => {
    setTab(k);
    setSelIds([]);
    setRsel(0);
    setDd(false);
    if (k.startsWith("c:")) setLastVideo(Number(k.split(":")[1]));
  };
  const goChapters = () => {
    const v = chapterVideos.find((c) => c.video === lastVideo) ?? chapterVideos[0];
    if (v) go(`c:${v.video}:0`);
  };
  const addScreen = () => {
    if (design.screens.length > MAX_SCREENS) return;
    // Перший вільний номер: «Menu 1», «Menu 2»… (після видалення номер не повторюється двічі).
    let n = 1;
    while (design.screens.some((x) => x.name === e.newMenuName(n))) n++;
    const sc = newScreen(e.newMenuName(n), design.screens[0].bg);
    editDesign((d) => ({ ...d, screens: [...d.screens, sc] }));
    go(`s:${sc.id}`);
  };
  const deleteScreen = (id: string) => {
    editDesign((d) => {
      d.screens = d.screens.filter((x) => x.id !== id);
      d.tabOrder = d.tabOrder?.filter((k) => k !== `s:${id}`);
      for (const sc of d.screens)
        for (const el of sc.elements) if (el.action.type === "menu" && el.action.screen === id) el.action = { type: "none" };
      return d;
    });
    if (tab === `s:${id}`) go("s:main");
  };

  // Порядок вкладок після «Main menu» (вона завжди перша): збережений, а нові — у кінці.
  const tabKeys = [
    ...(hasPicker ? ["picker"] : []),
    ...(chapterVideos.length ? ["chapters"] : []),
    ...design.screens.slice(1).map((x) => `s:${x.id}`),
  ];
  const savedOrder = (design.tabOrder ?? []).filter((k) => tabKeys.includes(k));
  const order = tabDrag?.moved ? tabDrag.order : [...savedOrder, ...tabKeys.filter((k) => !savedOrder.includes(k))];

  const tabDown = (k: string, label: string) => (ev: PointerEvent<HTMLButtonElement>) => {
    if (ev.button !== 0) return;
    ev.currentTarget.setPointerCapture(ev.pointerId);
    const wrap = tabEls.current.get(k);
    const left = wrap?.parentElement?.getBoundingClientRect().left ?? 0;
    const px = ev.clientX - left;
    const w = wrap?.offsetWidth ?? 120;
    const grab = px - ((wrap?.offsetLeft ?? 0) + w / 2);
    setTabDrag({ key: k, order, sx: ev.clientX, moved: false, px, grab, w, label });
  };
  const tabMove = (ev: PointerEvent<HTMLButtonElement>) => {
    if (!tabDrag) return;
    const left = tabEls.current.get(tabDrag.key)?.parentElement?.getBoundingClientRect().left ?? 0;
    const px = ev.clientX - left;
    if (!tabDrag.moved && Math.abs(ev.clientX - tabDrag.sx) < 6) return;
    // Нове місце — скільки інших вкладок лівіше від вказівника.
    const others = tabDrag.order.filter((k) => k !== tabDrag.key);
    const at = others.filter((k) => {
      const r = tabEls.current.get(k)?.getBoundingClientRect();
      return r ? r.left + r.width / 2 < ev.clientX : false;
    }).length;
    const next = [...others.slice(0, at), tabDrag.key, ...others.slice(at)];
    setTabDrag({ ...tabDrag, order: next, moved: true, px });
  };
  const tabUp = () => {
    if (!tabDrag) return;
    const d = tabDrag;
    setTabDrag(null);
    if (!d.moved) return;
    dragged.current = true;
    setTimeout(() => (dragged.current = false), 0);
    editDesign((x) => {
      x.tabOrder = d.order;
      // Додаткові меню на диску йдуть у тому самому порядку, що й вкладки.
      const rank = (id: string) => d.order.indexOf(`s:${id}`);
      x.screens = [x.screens[0], ...x.screens.slice(1).sort((a, b) => rank(a.id) - rank(b.id))];
      return x;
    });
  };

  // ── Полотно: перетягування, масштаб, прилипання, рамка вибору ─────
  const toFrame = (ev: { clientX: number; clientY: number }) => {
    const r = cv.current!.getBoundingClientRect();
    return { x: ((ev.clientX - r.left) / r.width) * W, y: ((ev.clientY - r.top) / r.height) * H };
  };
  const boxOf = (id: string): Box | null => {
    const it = items.find((i) => i.el === id);
    return it ? { x: it.x, y: it.y, w: it.w, h: it.h } : null;
  };
  const shownBox = (it: MenuItem): Box => {
    const b = { x: it.x, y: it.y, w: it.w, h: it.h };
    if (!drag || !it.el || !drag.ids.includes(it.el)) return b;
    if (drag.mode === "move") {
      const st = drag.start[it.el] ?? b;
      return { ...st, x: st.x + drag.dx, y: st.y + drag.dy };
    }
    return drag.rbox ?? b;
  };

  const snapBox = (b: Box, alt: boolean, skip: string[]): { b: Box; v: number[]; h: number[] } => {
    if (!snap || alt) return { b, v: [], h: [] };
    const others = items.filter((i) => i.el && i.kind !== "grid" && !skip.includes(i.el));
    const xs = [SAFE.x, SAFE.x + SAFE.w, W / 2, ...guides.v, ...others.flatMap((o) => [o.x, o.x + o.w / 2, o.x + o.w])];
    const ys = [SAFE.y, SAFE.y + SAFE.h, H / 2, ...guides.h, ...others.flatMap((o) => [o.y, o.y + o.h / 2, o.y + o.h])];
    const best = (lines: number[], own: number[]) => {
      let r: { d: number; at: number } | null = null;
      for (const l of lines)
        for (const o of own) {
          const d = l - o;
          if (Math.abs(d) <= SNAP && (!r || Math.abs(d) < Math.abs(r.d))) r = { d, at: l };
        }
      return r;
    };
    const bx = best(xs, [b.x, b.x + b.w / 2, b.x + b.w]);
    const by = best(ys, [b.y, b.y + b.h / 2, b.y + b.h]);
    return { b: { ...b, x: b.x + (bx?.d ?? 0), y: b.y + (by?.d ?? 0) }, v: bx ? [bx.at] : [], h: by ? [by.at] : [] };
  };

  const startDrag = (ev: PointerEvent, it: MenuItem, mode: Drag["mode"]) => {
    ev.stopPropagation();
    cv.current?.focus();
    if (remote) {
      if (it.button !== null) setRsel(it.button);
      return;
    }
    if (!it.el) return;
    const id = it.el;
    if (ev.shiftKey && mode === "move") {
      // Shift + клік додає до вибраного або прибирає з нього.
      setSelIds(selIds.includes(id) ? selIds.filter((x) => x !== id) : [...selIds, id]);
      return;
    }
    const ids = mode === "move" && selIds.includes(id) && selIds.length > 1 ? selIds : [id];
    if (ids.length === 1) setSel(id);
    const start: Record<string, Box> = {};
    for (const x of ids) {
      const b = boxOf(x);
      if (b) start[x] = b;
    }
    const p = toFrame(ev);
    cv.current?.setPointerCapture(ev.pointerId);
    setDrag({ ids, mode, sx: p.x, sy: p.y, start, dx: 0, dy: 0, rbox: null, moved: false });
  };

  const onDown = (ev: PointerEvent) => {
    if (remote) return;
    // Клік по порожньому місцю: рамка вибору (з Shift — додає до вибраного).
    const p = toFrame(ev);
    cv.current?.setPointerCapture(ev.pointerId);
    setMarq({ x0: p.x, y0: p.y, x1: p.x, y1: p.y, add: ev.shiftKey });
  };

  const onMove = (ev: PointerEvent) => {
    if (marq) {
      const p = toFrame(ev);
      setMarq({ ...marq, x1: p.x, y1: p.y });
      return;
    }
    if (!drag) return;
    const p = toFrame(ev);
    const dx = p.x - drag.sx;
    const dy = p.y - drag.sy;
    const moved = drag.moved || Math.abs(dx) + Math.abs(dy) > 1;
    if (drag.mode === "move") {
      const all = union(Object.values(drag.start));
      const r = snapBox({ ...all, x: all.x + dx, y: all.y + dy }, ev.altKey, drag.ids);
      setSnapLines({ v: r.v, h: r.h });
      setDrag({ ...drag, dx: r.b.x - all.x, dy: r.b.y - all.y, moved });
      return;
    }
    const id = drag.ids[0];
    const b = drag.start[id];
    if (!b) return;
    const isGrid = id === "grid";
    const isBar = els.find((x) => x.id === id)?.kind === "bar";
    const left = drag.mode === "tl" || drag.mode === "bl";
    const top = drag.mode === "tl" || drag.mode === "tr";
    let w = Math.max(10, b.w + (left ? -dx : dx));
    let h = Math.max(6, b.h + (top ? -dy : dy));
    if (!isGrid) {
      // Текст і кнопки масштабуються пропорційно (змінюється розмір шрифту); смужка — лише в ширину.
      const k = isBar ? w / b.w : Math.max(w / b.w, h / b.h);
      w = b.w * k;
      h = isBar ? b.h : b.h * k;
    }
    setDrag({ ...drag, rbox: { x: left ? b.x + b.w - w : b.x, y: top ? b.y + b.h - h : b.y, w, h }, moved: true });
  };

  const onUp = () => {
    if (marq) {
      const m = marq;
      setMarq(null);
      const r = { x: Math.min(m.x0, m.x1), y: Math.min(m.y0, m.y1), w: Math.abs(m.x1 - m.x0), h: Math.abs(m.y1 - m.y0) };
      if (r.w < 3 && r.h < 3) {
        if (!m.add) setSelIds([]);
        return;
      }
      const hit = items
        .filter((i) => i.el && i.x < r.x + r.w && r.x < i.x + i.w && i.y < r.y + r.h && r.y < i.y + i.h)
        .map((i) => i.el as string);
      setSelIds(m.add ? [...new Set([...selIds, ...hit])] : [...new Set(hit)]);
      return;
    }
    if (!drag) return;
    setSnapLines(NO_GUIDES);
    const d = drag;
    setDrag(null);
    if (!d.moved) return;
    const next = applyDrag(design, screenId, d);
    editDesign(() => next);
  };

  const nudge = (dx: number, dy: number) => {
    if (!selIds.length) return;
    editDesign((d) => {
      for (const id of selIds) {
        const b = boxOf(id);
        if (b) placeIn(d, screenId, id, b.x + dx, b.y + dy, b.w);
      }
      return d;
    });
  };

  const alignSel = (how: AlignHow) => {
    const bs = selIds.map((id) => ({ id, b: boxOf(id) })).filter((x): x is { id: string; b: Box } => !!x.b);
    if (!bs.length) return;
    const R = bs.length === 1 || alignTo === "frame" ? SAFE : union(bs.map((x) => x.b));
    editDesign((d) => {
      for (const { id, b } of bs) {
        let { x, y } = b;
        if (how === "left") x = R.x;
        if (how === "hcenter") x = R.x + R.w / 2 - b.w / 2;
        if (how === "right") x = R.x + R.w - b.w;
        if (how === "top") y = R.y;
        if (how === "vmiddle") y = R.y + R.h / 2 - b.h / 2;
        if (how === "bottom") y = R.y + R.h - b.h;
        placeIn(d, screenId, id, x, y, b.w);
      }
      return d;
    });
  };

  /** Перетягування відео зі списку файлів на полотно: нова кнопка, яка грає це відео. */
  const startFileDrag = (v: Video) => (ev: PointerEvent) => {
    if (ev.button !== 0 || remote) return;
    ev.preventDefault();
    let cur = { video: v, x: ev.clientX, y: ev.clientY };
    let moved = false;
    const move = (p: globalThis.PointerEvent) => {
      moved = moved || Math.abs(p.clientX - cur.x) + Math.abs(p.clientY - cur.y) > 4;
      cur = { video: v, x: p.clientX, y: p.clientY };
      if (moved) setFileDrag(cur);
    };
    const up = (p: globalThis.PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setFileDrag(null);
      const r = cv.current?.getBoundingClientRect();
      if (!moved || !r || p.clientX < r.left || p.clientX > r.right || p.clientY < r.top || p.clientY > r.bottom) return;
      const f = toFrame(p);
      const el = newEl("button", { text: videoLabel(v), x: round(f.x), y: round(f.y - 19), size: 22, align: "center", action: { type: "play", video: v.id } });
      editEls((list) => {
        list.push(el);
      });
      setSel(el.id);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  /** Рівні проміжки між вибраними: крайні лишаються, решта стає між ними. */
  const distribute = (axis: "x" | "y") => {
    const bs = selIds.map((id) => ({ id, b: boxOf(id) })).filter((x): x is { id: string; b: Box } => !!x.b);
    if (bs.length < 3) return;
    const pos = (b: Box) => (axis === "x" ? b.x : b.y);
    const len = (b: Box) => (axis === "x" ? b.w : b.h);
    bs.sort((a, b) => pos(a.b) - pos(b.b));
    const first = bs[0].b;
    const last = bs[bs.length - 1].b;
    const gap = (pos(last) + len(last) - pos(first) - bs.reduce((t, x) => t + len(x.b), 0)) / (bs.length - 1);
    editDesign((d) => {
      let at = pos(first);
      for (const { id, b } of bs) {
        placeIn(d, screenId, id, axis === "x" ? at : b.x, axis === "y" ? at : b.y, b.w);
        at += len(b) + gap;
      }
      return d;
    });
  };

  // ── Напрямні: тягнути з лінійки на полотно; назад на лінійку — прибрати ─────
  const startGuide = (axis: "v" | "h", index: number | null) => (ev: PointerEvent) => {
    if (remote || ev.button !== 0) return;
    ev.stopPropagation();
    ev.preventDefault();
    const max = axis === "v" ? W : H;
    const calc = (p: { clientX: number; clientY: number }) => {
      const f = toFrame(p);
      const v = axis === "v" ? f.x : f.y;
      return { pos: Math.round(Math.min(max, Math.max(0, v))), out: v < 0 || v > max };
    };
    let cur: GuideDrag = { axis, index, ...calc(ev) };
    setGdrag(cur);
    const move = (p: globalThis.PointerEvent) => {
      cur = { ...cur, ...calc(p) };
      setGdrag(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setGdrag(null);
      const before = index === null ? null : guides[axis][index];
      if ((index === null && cur.out) || (index !== null && !cur.out && cur.pos === before)) return;
      editDesign((d) => {
        const g = d.guides ?? { v: [], h: [] };
        const list = [...g[axis]];
        if (index !== null) list.splice(index, 1);
        if (!cur.out) list.push(cur.pos);
        d.guides = { ...g, [axis]: list };
        return d;
      });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const press = (b: number) => {
    if (!page) return;
    const it = page.items[page.buttons[b]];
    if (!it) return;
    setPressed(true);
    setTimeout(() => setPressed(false), 260);
    const tg = it.target;
    if (!tg) setSaid(e.pressed(it.label));
    else if (tg.type === "page") {
      const k = pages[tg.page]?.key;
      if (k) {
        setTimeout(() => go(k), 280);
        setSaid(null);
      }
    } else if (tg.type === "playAll") setSaid(e.playsAll);
    else if (tg.type === "play") setSaid(e.plays(labelOf(tg.video)));
    else setSaid(e.playsChapter(labelOf(tg.video), tg.chapter + 1));
  };

  const onKey = (ev: KeyboardEvent) => {
    if (remote) {
      if (!page || !page.nav.length) return;
      const n = page.nav[Math.min(rsel, page.nav.length - 1)];
      const goTo = { ArrowUp: n[0], ArrowDown: n[1], ArrowLeft: n[2], ArrowRight: n[3] }[ev.key];
      if (goTo !== undefined) {
        ev.preventDefault();
        setRsel(goTo);
        setSaid(null);
      } else if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        press(Math.min(rsel, page.nav.length - 1));
      }
      return;
    }
    const step = ev.shiftKey ? 10 : 1;
    const arrows: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    const mod = ev.ctrlKey || ev.metaKey;
    if (arrows[ev.key] && selIds.length) {
      ev.preventDefault();
      nudge(...arrows[ev.key]);
    } else if ((ev.key === "Delete" || ev.key === "Backspace") && selIds.length) {
      ev.preventDefault();
      removeEls(selIds);
    } else if (mod && ev.key.toLowerCase() === "z") {
      ev.preventDefault();
      undoDesign();
    } else if (mod && ev.key.toLowerCase() === "d" && sel) {
      ev.preventDefault();
      duplicate(sel);
    } else if (mod && ev.key.toLowerCase() === "a") {
      ev.preventDefault();
      setSelIds(items.filter((i) => i.el && i.kind !== "grid").map((i) => i.el as string));
    } else if (ev.key === "Escape") {
      setSelIds([]);
    }
  };

  // ── Перевірки ─────────────────────────────────────────
  const probs = pv?.problems ?? [];
  const missing = videosWithoutButton(design, videos);
  const goProblem = (p: Problem) => {
    setRemote(false);
    setTab(p.page);
    setSel(p.el);
  };
  const addMissing = () => {
    editDesign((d) => {
      const main = d.screens[0];
      const btns = main.elements.filter((x) => x.kind === "button");
      let y = btns.length ? Math.max(...btns.map((b) => b.y + (b.size * 58) / 26)) : 205;
      let x = 72;
      for (const v of missing) {
        if (y > 440) {
          x = 372;
          y = 205;
        }
        main.elements.push(newEl("button", { text: videoLabel(v), x, y: Math.round(y), size: 22, action: { type: "play", video: v.id } }));
        y += (22 * 58) / 26;
      }
      return d;
    });
    go("s:main");
  };
  const passed: string[] = [];
  const issues: { text: string; fix: (() => void) | null; fixLabel: string }[] = [];
  const firstOf = (k: Problem["kind"]) => probs.find((p) => p.kind === k);
  const na = firstOf("noAction");
  if (na) issues.push({ text: problemText(na), fix: () => goProblem(na), fixLabel: e.show });
  else passed.push(e.chkActions);
  const os = firstOf("outsideSafe");
  if (os) issues.push({ text: problemText(os), fix: () => goProblem(os), fixLabel: e.show });
  else passed.push(e.chkSafe);
  for (const k of ["overlap", "noButtons", "tooManyButtons", "missingFont"] as const) {
    const p = firstOf(k);
    if (p) issues.push({ text: problemText(p), fix: () => goProblem(p), fixLabel: e.show });
  }
  if (missing.length && videos.length)
    issues.push({ text: e.chkNoButtonFor(missing.map((v) => videoLabel(v)).join(", ")), fix: addMissing, fixLabel: e.addButtons });
  passed.push(e.chkColors(design.look === "plate" ? 4 : 2));
  const lower = (x: string) => x.charAt(0).toLowerCase() + x.slice(1);

  // ── Розмітка ──────────────────────────────────────────
  type Tab = { key: string; label: string; on: boolean; onClick: () => void; chevron?: boolean; dd?: boolean; del?: () => void };
  const tabOf = (k: string): Tab | null => {
    if (k === "picker") return { key: k, label: e.tabPicker, on: tab === "picker", onClick: () => go("picker") };
    if (k === "chapters") {
      if (!chapterVideos.length) return null;
      const v = curChapter?.video ?? (chapterVideos.find((c) => c.video === lastVideo) ?? chapterVideos[0]).video;
      return {
        key: k,
        label: e.tabChapters(labelOf(v)),
        on: !!curChapter,
        onClick: () => (curChapter && chapterVideos.length > 1 ? setDd(!dd) : goChapters()),
        chevron: chapterVideos.length > 1,
        dd: true,
      };
    }
    const sc = design.screens.find((x) => `s:${x.id}` === k);
    return sc ? { key: k, label: sc.name, on: tab === k, onClick: () => go(k), del: () => deleteScreen(sc.id) } : null;
  };
  const tabs: Tab[] = [
    { key: "s:main", label: e.tabMain, on: tab === "s:main", onClick: () => go("s:main") },
    ...order.map(tabOf).filter((x): x is Tab => !!x),
  ];

  const ticksX = Array.from({ length: W / 10 + 1 }, (_, i) => i * 10);
  const ticksY = Array.from({ length: H / 10 + 1 }, (_, i) => i * 10);
  const multi = selIds.length > 1;

  return (
    <>
      <div className="head">
        <h1>{e.title}</h1>
        {s.menuOn && (
          <button
            className={`btn sm ${remote ? "on" : ""}`}
            title={e.remoteHint}
            onClick={() => {
              setRemote(!remote);
              setRsel(0);
              setSaid(null);
              setSelIds([]);
              cv.current?.focus();
            }}
            disabled={!app}
          >
            {remote ? e.stopRemote : e.tryRemote}
          </button>
        )}
        <button className="btn acc sm" onClick={() => onGo("burn")}>
          {e.next}
        </button>
      </div>
      <div className="grid editor4">
        <div className="ed-left">
          {s.menuOn && (
            <div className="etabs" role="tablist">
              {tabs.map((x, i) => (
                <span
                  key={x.key}
                  className={`etab-wrap ${tabDrag?.moved && tabDrag.key === x.key ? "dragging" : ""}`}
                  ref={(el) => {
                    if (el) tabEls.current.set(x.key, el);
                    else tabEls.current.delete(x.key);
                  }}
                >
                  <button
                    role="tab"
                    aria-selected={x.on}
                    className={`etab ${x.on ? "on" : ""} ${i === 0 ? "first" : ""} ${x.del ? "del" : ""}`}
                    onClick={() => !dragged.current && x.onClick()}
                    onPointerDown={i === 0 ? undefined : tabDown(x.key, x.label)}
                    onPointerMove={i === 0 ? undefined : tabMove}
                    onPointerUp={i === 0 ? undefined : tabUp}
                    onPointerCancel={i === 0 ? undefined : tabUp}
                  >
                    <span>{x.label}</span>
                    {x.chevron && (
                      <svg className="chev" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
                        <path d="M2.5 4.5L6 8l3.5-3.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    )}
                  </button>
                  {x.del && (
                    <button className="etab-x" aria-label={e.deleteMenu(x.label)} title={e.deleteMenu(x.label)} onClick={x.del}>
                      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                        <path d="M1.5 1.5l7 7M8.5 1.5l-7 7" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
                      </svg>
                    </button>
                  )}
                  {x.dd && dd && (
                    <div className="dd" role="listbox">
                      {chapterVideos.map((c) => (
                        <button
                          key={c.video}
                          role="option"
                          aria-selected={curChapter?.video === c.video}
                          className={curChapter?.video === c.video ? "on" : ""}
                          onClick={() => go(`c:${c.video}:0`)}
                        >
                          <span className="mono">{c.video + 1}</span> {labelOf(c.video)}
                        </button>
                      ))}
                    </div>
                  )}
                </span>
              ))}
              {tabDrag?.moved && (
                // Напівпрозора копія вкладки йде за мишею, поки її перетягуєш.
                <div className="etab-ghost" style={{ left: tabDrag.px - tabDrag.grab - tabDrag.w / 2, width: tabDrag.w }} aria-hidden="true">
                  <span>{tabDrag.label}</span>
                </div>
              )}
              {design.screens.length <= MAX_SCREENS && (
                <button className="etab add" onClick={addScreen}>
                  {e.addMenu}
                </button>
              )}
            </div>
          )}
          <section className={`card canvas ${s.menuOn ? "tabbed" : ""}`}>
            {!s.menuOn ? (
              <div className="tv off">
                <Status kind="info" />
                <b>{e.noMenuTitle}</b>
                <span className="muted">{e.noMenuText}</span>
              </div>
            ) : (
              <>
                <div className="tools">
                  {!remote && (
                    <>
                      <button className="btn sm tool" onClick={() => add("text")} title={e.addText} aria-label={e.addText}>
                        {TOOL_ICONS.text}
                        <span className="tl">{e.addText}</span>
                      </button>
                      <button className="btn sm tool" onClick={() => add("button")} title={e.addButton} aria-label={e.addButton}>
                        {TOOL_ICONS.button}
                        <span className="tl">{e.addButton}</span>
                      </button>
                      <button className="btn sm tool" onClick={undoDesign} disabled={!canUndo()} title={e.undoTip} aria-label={e.undo}>
                        {TOOL_ICONS.undo}
                        <span className="tl">{e.undo}</span>
                      </button>
                      <span className={`help ${help ? "open" : ""}`}>
                        <button aria-label={e.shortcuts} aria-expanded={help} onClick={() => setHelp(!help)}>
                          ?
                        </button>
                        <span className="pop" role="tooltip">
                          <b>{e.shortcuts}</b>
                          {e.shortcutList.map(([what, keys]) => (
                            <div key={what}>
                              <span>{what}</span>
                              <kbd>{keys}</kbd>
                            </div>
                          ))}
                        </span>
                      </span>
                    </>
                  )}
                  {curChapter && chapterCount > 1 && (
                    <span className="pager">
                      <button
                        className="btn sm"
                        aria-label={e.prevPage}
                        disabled={curChapter.page === 0}
                        onClick={() => go(`c:${curChapter.video}:${curChapter.page - 1}`)}
                      >
                        ‹
                      </button>
                      <span className="mono">{e.pageOf(curChapter.page + 1, chapterCount)}</span>
                      <button
                        className="btn sm"
                        aria-label={e.nextPage}
                        disabled={curChapter.page + 1 >= chapterCount}
                        onClick={() => go(`c:${curChapter.video}:${curChapter.page + 1}`)}
                      >
                        ›
                      </button>
                    </span>
                  )}
                  <span className="spacer" />
                  <span className="muted mono tech">{e.tvTech(s.standard)}</span>
                  {!remote && (
                    <>
                      <button className={`btn sm tg tool ${snap ? "on" : ""}`} aria-pressed={snap} onClick={() => setSnap(!snap)} title={e.snap} aria-label={e.snap}>
                        {TOOL_ICONS.snap}
                        <span className="tl">{e.snap}</span>
                      </button>
                      <button className={`btn sm tg tool ${safe ? "on" : ""}`} aria-pressed={safe} onClick={() => setSafe(!safe)} title={e.safe} aria-label={e.safe}>
                        {TOOL_ICONS.safe}
                        <span className="tl">{e.safe}</span>
                      </button>
                    </>
                  )}
                </div>

                <div className="ed-stage">
                  <div className="corner">
                    {!remote && (guides.v.length > 0 || guides.h.length > 0) && (
                      <button
                        title={e.clearGuides}
                        aria-label={e.clearGuides}
                        onClick={() =>
                          editDesign((d) => {
                            d.guides = { v: [], h: [] };
                            return d;
                          })
                        }
                      >
                        <XIcon />
                      </button>
                    )}
                  </div>
                  <div className="ruler top" onPointerDown={startGuide("h", null)} aria-hidden="true">
                    {ticksX.map((x) => (
                      <i key={x} className={x % 50 === 0 ? "big" : ""} style={{ left: `${(x / W) * 100}%` }} />
                    ))}
                    {ticksX
                      .filter((x) => x % 100 === 0 && x < W)
                      .map((x) => (
                        <span key={x} style={{ left: `${(x / W) * 100}%` }}>
                          {x}
                        </span>
                      ))}
                  </div>
                  <div className="ruler left" onPointerDown={startGuide("v", null)} aria-hidden="true">
                    {ticksY.map((y) => (
                      <i key={y} className={y % 50 === 0 ? "big" : ""} style={{ top: `${(y / H) * 100}%` }} />
                    ))}
                    {ticksY
                      .filter((y) => y % 100 === 0 && y < H)
                      .map((y) => (
                        <span key={y} style={{ top: `${(y / H) * 100}%` }}>
                          {y}
                        </span>
                      ))}
                  </div>
                  <div
                    className={`tv ed ${remote ? "remote" : ""}`}
                    ref={cv}
                    tabIndex={0}
                    role="application"
                    aria-label={remote ? e.remoteHint : e.editHint}
                    onKeyDown={onKey}
                    onPointerDown={onDown}
                    onPointerMove={onMove}
                    onPointerUp={onUp}
                    onPointerCancel={onUp}
                  >
                    {pv?.motion ? (
                      <MotionCanvas m={pv.motion} bg={screen ? screen.bg : design.chapters.bg} playing={playing} t={loopT} onT={setLoopT} />
                    ) : pv?.png ? (
                      <img src={pv.png} alt="" draggable={false} />
                    ) : (
                      <span className="muted tv-note">{!app ? e.browserOnly : e.loading}</span>
                    )}
                    {!remote && safe && <div className="safe" style={pct(SAFE)} />}
                    {!remote &&
                      (["v", "h"] as const).flatMap((axis) =>
                        guides[axis].map((at, i) =>
                          gdrag && gdrag.axis === axis && gdrag.index === i ? null : (
                            <div
                              key={`${axis}${i}`}
                              className={`uguide ${axis}`}
                              style={axis === "v" ? { left: `${(at / W) * 100}%` } : { top: `${(at / H) * 100}%` }}
                              onPointerDown={startGuide(axis, i)}
                            />
                          ),
                        ),
                      )}
                    {gdrag && (
                      <div
                        className={`uguide ${gdrag.axis} ${gdrag.out ? "out" : ""}`}
                        style={gdrag.axis === "v" ? { left: `${(gdrag.pos / W) * 100}%` } : { top: `${(gdrag.pos / H) * 100}%` }}
                      />
                    )}
                    {snapLines.v.map((x) => (
                      <div key={`v${x}`} className="guide v" style={{ left: `${(x / W) * 100}%` }} />
                    ))}
                    {snapLines.h.map((y) => (
                      <div key={`h${y}`} className="guide h" style={{ top: `${(y / H) * 100}%` }} />
                    ))}
                    {items
                      .filter((it) => (remote ? it.button !== null : !!it.el))
                      .map((it, i) => {
                        const on = remote ? it.button === rsel : !!it.el && selIds.includes(it.el);
                        return (
                          <div
                            key={`${it.el ?? "b"}-${i}`}
                            className={`hb ${it.kind} ${on ? (multi && !remote ? "multi" : "sel") : ""}`}
                            style={pct(shownBox(it))}
                            title={it.label}
                            onPointerDown={(ev) => startDrag(ev, it, "move")}
                            onDoubleClick={() => {
                              if (remote) {
                                if (it.button !== null) press(it.button);
                                return;
                              }
                              const el = els.find((q) => q.id === it.el);
                              if (el && el.kind !== "bar" && el.role !== "title" && el.role !== "subtitle") setInline({ id: el.id, text: el.text });
                            }}
                          >
                            {on &&
                              !remote &&
                              !multi &&
                              (["tl", "tr", "bl", "br"] as Corner[]).map((c) => (
                                <i key={c} className={`h ${c}`} onPointerDown={(ev) => startDrag(ev, it, c)} />
                              ))}
                          </div>
                        );
                      })}
                    {inline &&
                      !remote &&
                      (() => {
                        const el = els.find((q) => q.id === inline.id);
                        const it = items.find((q) => q.el === inline.id);
                        if (!el || !it) return null;
                        const k = (cv.current?.clientWidth || W) / W;
                        const thumb = it.kind === "thumb";
                        const size = el.size * k;
                        const box = thumb ? { x: it.x, y: it.y + it.h - el.size * 2.1, w: it.w, h: el.size * 1.9 } : { x: it.x - 4, y: it.y, w: Math.max(it.w + 8, 120), h: it.h };
                        const css = el.fontFile ? `700 1em "${el.fontName ?? "Manrope"}", Manrope, sans-serif` : (FONTS.find((f) => f.id === el.font)?.css ?? "700 1em Manrope");
                        const done = (keep: boolean) => {
                          if (keep && inline.text !== el.text) editEl(el.id, (q) => void (q.text = inline.text));
                          setInline(null);
                          cv.current?.focus();
                        };
                        return (
                          <input
                            className="inline-edit"
                            autoFocus
                            value={inline.text}
                            aria-label={el.kind === "button" ? e.label : e.text}
                            style={{
                              ...pct(box),
                              font: css.replace("1em", `${size}px`),
                              color: el.color,
                              textAlign: thumb || el.align === "center" ? "center" : el.align,
                            }}
                            onFocus={(x) => x.target.select()}
                            onChange={(x) => setInline({ ...inline, text: x.target.value })}
                            onPointerDown={(x) => x.stopPropagation()}
                            onDoubleClick={(x) => x.stopPropagation()}
                            onKeyDown={(x) => {
                              x.stopPropagation();
                              if (x.key === "Enter") done(true);
                              if (x.key === "Escape") done(false);
                            }}
                            onBlur={() => done(true)}
                          />
                        );
                      })()}
                    {marq && (
                      <div
                        className="marquee"
                        style={pct({ x: Math.min(marq.x0, marq.x1), y: Math.min(marq.y0, marq.y1), w: Math.abs(marq.x1 - marq.x0), h: Math.abs(marq.y1 - marq.y0) })}
                      />
                    )}
                  </div>
                </div>
                {pv?.motion && (
                  <LoopBar
                    secs={Math.min(30, Math.max(5, (screen ? screen.bg : design.chapters.bg).loopSecs ?? 15))}
                    t={loopT}
                    playing={playing}
                    frames={pv.motion.frames.length > 0}
                    onPlay={() => setPlaying((p) => !p)}
                    onT={(v) => {
                      setPlaying(false);
                      setLoopT(v);
                    }}
                  />
                )}
                {err && (
                  <div className="chk">
                    <Status kind="warn" />
                    <span className="breakable">{err}</span>
                  </div>
                )}
                {remote ? (
                  <div className="said">{said ?? e.remoteHint}</div>
                ) : (
                  <div className="checks">
                    <i className={`dot ${issues.length ? "warn" : ""}`} />
                    <span>{issues.length ? e.chkAttention(issues.length) : e.chkAllPassed(passed.length)}</span>
                    {issues.map((x, i) => (
                      <span key={i} className="issue">
                        <span className="breakable">{x.text}</span>
                        {x.fix && (
                          <button className="btn sm" onClick={x.fix}>
                            {x.fixLabel}
                          </button>
                        )}
                      </span>
                    ))}
                    {passed.map((x) => (
                      <span key={x} className="det">
                        {lower(x)}
                      </span>
                    ))}
                  </div>
                )}
              </>
            )}
          </section>
          {s.menuOn && !remote && videos.length > 0 && (
            <section className="card files">
              <div className="row" style={{ justifyContent: "space-between" }}>
                <h2>{e.projectFiles}</h2>
                <span className="muted">{e.filesHint}</span>
              </div>
              <div className="filelist">
                {videos.map((v) => (
                  <div key={v.id} className="file" onPointerDown={startFileDrag(v)} title={v.path}>
                    <i className="fthumb" style={v.thumb ? { backgroundImage: `url(${v.thumb})` } : undefined} />
                    <span className="fname">{videoLabel(v)}</span>
                    <span className="mono muted">{fmtTime(v.duration)}</span>
                  </div>
                ))}
              </div>
            </section>
          )}
          {fileDrag && (
            <div className="file ghost" style={{ left: fileDrag.x + 12, top: fileDrag.y + 12 }} aria-hidden="true">
              <i className="fthumb" style={fileDrag.video.thumb ? { backgroundImage: `url(${fileDrag.video.thumb})` } : undefined} />
              <span className="fname">{videoLabel(fileDrag.video)}</span>
            </div>
          )}
        </div>

        <section className="card props">
          {s.menuOn && multi ? (
            <MultiPanel
              count={selIds.length}
              alignTo={alignTo}
              onAlignTo={setAlignTo}
              onAlign={alignSel}
              onDistribute={distribute}
              canDelete={selIds.some((id) => els.some((q) => q.id === id && !q.role))}
              onDelete={() => removeEls(selIds)}
            />
          ) : !s.menuOn || (screen && !selEl) ? (
            <ScreenPanel
              design={design}
              screenId={screen?.id ?? "main"}
              menuOn={s.menuOn}
              after={s.menuAfter}
              app={app}
              onBg={editBg}
              onDelete={deleteScreen}
            />
          ) : selEl ? (
            <ElPanel
              el={selEl}
              boxW={(() => {
                const w = items.find((i) => i.el === selEl.id)?.w;
                const m = picMargin(selEl);
                return w === undefined ? null : m !== null ? w - 2 * m : w;
              })()}
              design={design}
              videos={videos}
              chapterVideos={chapterVideos.map((c) => c.video)}
              screenId={screen?.id ?? null}
              onEdit={(fn, record) => editEl(selEl.id, fn, record)}
              onCopy={() => duplicate(selEl.id)}
              onDelete={() => removeEls([selEl.id])}
              onAlign={alignSel}
            />
          ) : tab === "picker" ? (
            <PickerPanel design={design} app={app} onBg={editBg} videos={videos.filter((_, i) => chapterVideos.some((c) => c.video === i))} />
          ) : (
            curChapter &&
            videos[curChapter.video] && <ChapterPanel design={design} video={videos[curChapter.video]} app={app} onBg={editBg} />
          )}
          {s.menuOn && selEl?.kind === "button" && !multi && <LookCard design={design} />}
          <button className="btn acc next" onClick={() => onGo("burn")}>
            {e.next}
          </button>
        </section>
      </div>
    </>
  );
}

// ── Права панель ────────────────────────────────────────

/** Значки вирівнювання: лінія, до якої притискаються два прямокутники. */
function AlignIcon({ how }: { how: AlignHow }) {
  const v = how === "left" || how === "hcenter" || how === "right";
  const at = { left: 3, hcenter: 9, right: 15, top: 3, vmiddle: 9, bottom: 15 }[how];
  const rect = (len: number, off: number) => {
    const p = how === "left" || how === "top" ? at : how === "right" || how === "bottom" ? at - len : at - len / 2;
    return v ? <rect x={p} y={off} width={len} height="4" rx="1" /> : <rect x={off} y={p} width="4" height={len} rx="1" />;
  };
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true" fill="currentColor">
      {v ? <rect x={at - 0.75} y="1" width="1.5" height="16" rx=".75" /> : <rect x="1" y={at - 0.75} width="16" height="1.5" rx=".75" />}
      {rect(11, 4)}
      {rect(7, 10)}
    </svg>
  );
}

function AlignRow({ onAlign }: { onAlign: (how: AlignHow) => void }) {
  return (
    <div className="aligns">
      {(["left", "hcenter", "right", "top", "vmiddle", "bottom"] as AlignHow[]).map((h) => (
        <button key={h} title={e.alignTip[h]} aria-label={e.alignTip[h]} onClick={() => onAlign(h)}>
          <AlignIcon how={h} />
        </button>
      ))}
    </div>
  );
}

function MultiPanel({
  count,
  alignTo,
  onAlignTo,
  onAlign,
  onDistribute,
  canDelete,
  onDelete,
}: {
  count: number;
  alignTo: "sel" | "frame";
  onAlignTo: (a: "sel" | "frame") => void;
  onAlign: (how: AlignHow) => void;
  onDistribute: (axis: "x" | "y") => void;
  canDelete: boolean;
  onDelete: () => void;
}) {
  return (
    <>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>{e.selected(count)}</h2>
        {canDelete && (
          <button className="btn sm" onClick={onDelete}>
            {e.remove}
          </button>
        )}
      </div>
      <Field label={e.alignTo}>
        <Seg<"sel" | "frame"> value={alignTo} options={["sel", "frame"]} names={{ sel: e.alignToSel, frame: e.alignToFrame }} onChange={onAlignTo} />
      </Field>
      <AlignRow onAlign={onAlign} />
      <Field label={e.distribute}>
        <div className="dist">
          {(["x", "y"] as const).map((a) => (
            <button key={a} className="btn sm" disabled={count < 3} title={count < 3 ? e.distributeNeeds : undefined} onClick={() => onDistribute(a)}>
              <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true" fill="currentColor">
                {a === "x" ? (
                  <>
                    <rect x="1" y="2" width="1.5" height="14" rx=".75" />
                    <rect x="15.5" y="2" width="1.5" height="14" rx=".75" />
                    <rect x="6.5" y="5" width="5" height="8" rx="1" />
                  </>
                ) : (
                  <>
                    <rect x="2" y="1" width="14" height="1.5" rx=".75" />
                    <rect x="2" y="15.5" width="14" height="1.5" rx=".75" />
                    <rect x="5" y="6.5" width="8" height="5" rx="1" />
                  </>
                )}
              </svg>
              {a === "x" ? e.distributeX : e.distributeY}
            </button>
          ))}
        </div>
      </Field>
    </>
  );
}


function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="field">
      <span className="flabel">{label}</span>
      {children}
    </div>
  );
}

function Seg<T extends string>({
  value,
  options,
  onChange,
  names,
  icons,
}: {
  value: T;
  options: T[];
  onChange: (v: T) => void;
  names: Record<T, string>;
  /** Значки замість підписів (підпис лишається підказкою й назвою для читача екрана). */
  icons?: Partial<Record<T, ReactNode>>;
}) {
  return (
    <div className={`seg full ${icons ? "icons" : ""}`}>
      {options.map((o) => (
        <button
          key={o}
          className={value === o ? "on" : ""}
          onClick={() => onChange(o)}
          aria-pressed={value === o}
          aria-label={icons?.[o] ? names[o] : undefined}
          title={icons?.[o] ? names[o] : undefined}
        >
          {icons?.[o] ?? names[o]}
        </button>
      ))}
    </div>
  );
}

/** Вирівнювання тексту значками, як у Figma: три рядки, притиснуті ліворуч, по центру чи праворуч. */
const lines = (a: Align) => {
  const rows: [number, number][] = [
    [2, 14],
    [2, 10],
    [2, 12],
  ];
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      {rows.map(([, w], i) => {
        const x = a === "left" ? 2 : a === "right" ? 14 - w : 8 - w / 2;
        return <path key={i} d={`M${x} ${4 + i * 4}h${w}`} stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />;
      })}
    </svg>
  );
};
const ALIGN_ICONS: Record<Align, ReactNode> = { left: lines("left"), center: lines("center"), right: lines("right") };

function ElPanel({
  el,
  boxW,
  design,
  videos,
  chapterVideos,
  screenId,
  onEdit,
  onCopy,
  onDelete,
  onAlign,
}: {
  el: El;
  boxW: number | null;
  design: MenuDesign;
  videos: Video[];
  chapterVideos: number[];
  screenId: string | null;
  onEdit: (fn: (el: El) => void, record?: boolean) => void;
  onCopy: () => void;
  onDelete: () => void;
  onAlign: (how: AlignHow) => void;
}) {
  const role = el.role;
  const fixedText = role === "title" || role === "subtitle";
  const title = el.kind === "button" ? e.button : el.kind === "bar" ? e.bar : e.text;
  const opts: [string, string][] = [
    ["none", e.actNone],
    ["playAll", e.actPlayAll],
    ...videos.map((v): [string, string] => [`play:${v.id}`, e.actPlay(videoLabel(v))]),
  ];
  if (chapterVideos.length > 1) opts.push(["chapters:", e.actChaptersPick]);
  for (const i of chapterVideos) if (videos[i]) opts.push([`chapters:${videos[i].id}`, e.actChapters(videoLabel(videos[i]))]);
  for (const sc of design.screens) if (sc.id !== screenId) opts.push([`menu:${sc.id}`, e.actMenu(sc.id === "main" ? e.tabMain : sc.name)]);
  if (screenId !== "main") opts.push(["back", e.actBack]);
  const cur = actValue(el.action);
  if (!opts.some((o) => o[0] === cur)) opts.unshift([cur, e.actNone]);
  const roleNote = role === "back" ? e.roleBack : role === "next" ? e.roleNext : role === "prev" ? e.rolePrev : null;
  const picVideoId = el.kind === "button" && !role ? (el.action.type === "play" ? el.action.video : el.action.type === "chapters" ? el.action.video : null) : null;
  const picVideo = picVideoId ? videos.find((v) => v.id === picVideoId) : undefined;

  return (
    <>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>{title}</h2>
        {!role && (
          <div className="row" style={{ gap: 6 }}>
            <button className="btn sm" onClick={onCopy}>
              {e.copy}
            </button>
            <button className="btn sm" onClick={onDelete}>
              {e.remove}
            </button>
          </div>
        )}
      </div>
      {el.kind !== "bar" && (
        <Field label={el.kind === "button" ? e.label : e.text}>
          {fixedText ? (
            <span className="muted">{e.byApp}</span>
          ) : (
            <input className="inp" value={el.text} onChange={(x) => onEdit((q) => void (q.text = x.target.value))} />
          )}
        </Field>
      )}
      {el.kind === "button" &&
        (roleNote ? (
          <Field label={e.whenPressed}>
            <span className="muted">{roleNote}</span>
          </Field>
        ) : (
          <Field label={e.whenPressed}>
            <Select
              value={cur}
              label={e.whenPressed}
              groups={[{ options: opts.map(([v, n]) => ({ value: v, label: n })) }]}
              onChange={(v) => onEdit((q) => void (q.action = parseAct(v)))}
            />
          </Field>
        ))}
      {picVideo && (
        <>
          <Field label={e.showAs}>
            <Seg<"text" | "picture">
              value={el.picture ? "picture" : "text"}
              options={["text", "picture"]}
              names={{ text: e.showText, picture: e.showPicture }}
              onChange={(m) =>
                onEdit((q) => {
                  if (m === "picture") {
                    // Кадр стає на місце кнопки: та сама точка прив'язки, верх — там, де була плашка.
                    q.picture = true;
                    q.pictureW = q.pictureW || 180;
                    q.frame = q.frame ?? design.chapters.frame ?? "rounded";
                    if (q.align === "left" && boxW !== null) {
                      q.align = "center";
                      q.x = round(q.x + boxW / 2);
                    }
                  } else q.picture = false;
                })
              }
            />
          </Field>
          {el.picture && (
            <>
              <Field label={e.pictureWidth}>
                <Range
                  min={80}
                  max={400}
                  value={el.pictureW || 180}
                  onChange={(v, first) => onEdit((q) => void (q.pictureW = v), first)}
                  unit="px"
                />
              </Field>
              <Field label={e.frame}>
                <Seg<Frame>
                  value={el.frame === "oval" ? "circle" : (el.frame ?? "rounded")}
                  options={FRAMES}
                  names={e.frames}
                  onChange={(f) => onEdit((q) => void (q.frame = f))}
                />
              </Field>
              <Field label={e.videoPicture(videoLabel(picVideo))}>
                <ThumbSrcEditor
                  src={picVideo.menuThumb ?? null}
                  defaultAt={Math.min(picVideo.duration, picVideo.duration * 0.1 + 2)}
                  duration={picVideo.duration}
                  onChange={(x) => setMenuThumb(picVideo.id, x ?? undefined)}
                />
              </Field>
            </>
          )}
        </>
      )}
      {el.kind !== "bar" ? (
        <div className="two">
          <Field label={e.font}>
            <FontField el={el} onEdit={onEdit} />
          </Field>
          <Field label={e.size}>
            <NumField min={8} max={140} value={Math.round(el.size)} label={e.size} onChange={(v, first) => onEdit((q) => void (q.size = v), first)} />
          </Field>
        </div>
      ) : (
        <Field label={e.width}>
          <NumField min={4} max={576} value={Math.round(el.size)} label={e.width} onChange={(v, first) => onEdit((q) => void (q.size = v), first)} />
        </Field>
      )}
      <div className="field">
        <span className="flabel">{e.color}</span>
        <div className="sws">
          {[...TEXT_COLORS, design.highlight].filter((c, i, a) => a.indexOf(c) === i).map((c) => (
            <button
              key={c}
              className={`swb sm ${el.color.toUpperCase() === c.toUpperCase() ? "on" : ""}`}
              style={{ background: c }}
              aria-label={c}
              aria-pressed={el.color.toUpperCase() === c.toUpperCase()}
              onClick={() => onEdit((q) => void (q.color = c))}
            />
          ))}
          <ColorPicker
            value={el.color}
            on={![...TEXT_COLORS, design.highlight].some((c) => c.toUpperCase() === el.color.toUpperCase())}
            onChange={(c, phase) => onEdit((q) => void (q.color = c), phase === "start")}
          />
        </div>
      </div>
      {el.kind !== "bar" && (
        <Field label={e.align}>
          <Seg<Align>
            value={el.align}
            options={["left", "center", "right"]}
            names={e.alignNames}
            icons={ALIGN_ICONS}
            onChange={(a) =>
              onEdit((q) => {
                // Елемент лишається на місці: змінюється лише точка прив'язки.
                if (boxW !== null) {
                  const left = q.x - (q.align === "center" ? boxW / 2 : q.align === "right" ? boxW : 0);
                  q.x = round(anchorX(a, left, boxW));
                }
                q.align = a;
              })
            }
          />
        </Field>
      )}
      {el.kind === "button" && !role && (
        <Field label={e.icon}>
          <Seg<Icon> value={el.icon} options={["none", "play", "left", "right"]} names={e.iconNames} onChange={(i) => onEdit((q) => void (q.icon = i))} />
        </Field>
      )}
      {el.kind === "text" && (
        <Field label={e.spacing}>
          <NumField min={0} max={40} step={0.5} value={el.spacing} label={e.spacing} onChange={(v, first) => onEdit((q) => void (q.spacing = v), first)} />
        </Field>
      )}
      <Field label={`${e.alignTo} ${e.alignToFrame.toLowerCase()}`}>
        <AlignRow onAlign={onAlign} />
      </Field>
    </>
  );
}

/** Шрифт: вбудовані, встановлені на комп'ютері або свій файл. */
function FontField({ el, onEdit }: { el: El; onEdit: (fn: (el: El) => void, record?: boolean) => void }) {
  const [fonts, setFonts] = useState<InstalledFont[] | null>(null);
  useEffect(() => {
    let live = true;
    void listFonts().then((f) => live && setFonts(f));
    return () => {
      live = false;
    };
  }, []);
  const value = el.fontFile ? `file:${el.fontIndex ?? 0}:${el.fontFile}` : el.font;
  const known = !el.fontFile || (fonts ?? []).some((f) => f.path === el.fontFile && f.index === (el.fontIndex ?? 0));
  const choose = async (v: string) => {
    if (v === "__file") {
      const f = await pickFontFile();
      if (f)
        onEdit((q) => {
          q.fontFile = f.path;
          q.fontIndex = 0;
          q.fontName = f.name;
        });
      return;
    }
    if (v.startsWith("file:")) {
      const [, idx, ...rest] = v.split(":");
      const path = rest.join(":");
      const f = fonts?.find((x) => x.path === path && x.index === Number(idx));
      onEdit((q) => {
        q.fontFile = path;
        q.fontIndex = Number(idx);
        q.fontName = f?.name ?? q.fontName;
      });
      return;
    }
    onEdit((q) => {
      q.font = v as El["font"];
      delete q.fontFile;
      delete q.fontIndex;
      delete q.fontName;
    });
  };
  return (
    <Select
      value={value}
      label={e.font}
      onChange={(v) => void choose(v)}
      groups={[
        { label: e.fontBuiltIn, options: FONTS.map((f) => ({ value: f.id, label: f.name })) },
        {
          label: e.fontInstalled,
          options: [
            ...(!known ? [{ value, label: el.fontName ?? fileName(el.fontFile ?? "") }] : []),
            ...(fonts === null
              ? [{ value: "__loading", label: e.fontsLoading, disabled: true }]
              : fonts.map((f) => ({ value: `file:${f.index}:${f.path}`, label: f.name }))),
          ],
        },
        { options: [{ value: "__file", label: e.fontFile }] },
      ]}
    />
  );
}

function LookCard({ design }: { design: MenuDesign }) {
  const setHighlight = (c: string, record = true) =>
    editDesign((d) => {
      // Смужки кольору підсвітки змінюють колір разом із нею.
      for (const list of [...d.screens.map((x) => x.elements), d.chapters.elements])
        for (const el of list) if (el.kind === "bar" && el.color.toUpperCase() === d.highlight.toUpperCase()) el.color = c;
      d.highlight = c;
      return d;
    }, record);
  return (
    <div className="lookcard">
      <h2>{e.look}</h2>
      <span className="muted">{e.lookHint}</span>
      <div className="looks">
        {(["plate", "outline", "text"] as Look[]).map((l) => (
          <button key={l} className={`look ${design.look === l ? "on" : ""}`} onClick={() => editDesign((d) => ({ ...d, look: l }))}>
            <i className={`demo ${l}`}>Aa</i>
            <span>{e.looks[l]}</span>
          </button>
        ))}
      </div>
      <div className="field">
        <span className="flabel">{e.highlight}</span>
        <div className="sws">
          {HIGHLIGHTS.map((c) => (
            <button
              key={c}
              className={`swb hl round ${design.highlight === c ? "on" : ""}`}
              style={{ background: c }}
              title={e.highlightNames[c]}
              aria-label={e.highlightNames[c]}
              aria-pressed={design.highlight === c}
              onClick={() => setHighlight(c)}
            />
          ))}
          <ColorPicker
            value={design.highlight}
            on={!HIGHLIGHTS.includes(design.highlight)}
            onChange={(c, phase) => setHighlight(c, phase === "start")}
          />
          <span className="muted hl-hint">{e.highlightAll}</span>
        </div>
      </div>
    </div>
  );
}

type OnBg = (fn: (b: Bg) => void, record?: boolean) => void;

type BgMode = "ready" | "color" | "photo" | "video";
const bgMode = (b: Bg): BgMode => (b.video ? "video" : b.picture ? "photo" : b.color ? "color" : "ready");

function BgField({ bg, app, onBg, screen }: { bg: Bg; app: boolean; onBg: OnBg; screen: string | null }) {
  const mode = bgMode(bg);
  const setMode = (m: BgMode) => {
    if (m === mode) return;
    if (m === "ready")
      onBg((b) => {
        b.picture = null;
        b.color = null;
        b.video = null;
      });
    else if (m === "color")
      onBg((b) => {
        b.color = b.color ?? "#1A1A1E";
        b.picture = null;
        b.video = null;
      });
    else if (m === "photo") {
      onBg((b) => void (b.video = null));
      if (!bg.picture) void pickMenuPicture(screen);
    } else void pickMenuVideo(screen);
  };
  const secs = Math.min(30, Math.max(5, bg.loopSecs ?? 15));
  const anim: Anim = bg.anim ?? "none";
  const dur = bg.videoDuration ?? 0;
  return (
    <>
      <div className="field">
        <span className="flabel">{e.background}</span>
        <Seg<BgMode> value={mode} options={["ready", "color", "photo", "video"]} names={e.bgModes} onChange={setMode} />
        {mode === "ready" && (
          <div className="sws bgs">
            {PRESETS.map((p) => (
              <button
                key={p}
                className={`swb ${bg.preset === p ? "on" : ""}`}
                style={{ background: PRESET_CSS[p] }}
                title={e.presets[p]}
                aria-label={e.presets[p]}
                aria-pressed={bg.preset === p}
                onClick={() =>
                  onBg((b) => {
                    b.preset = p;
                    b.picture = null;
                    b.color = null;
                    b.video = null;
                  })
                }
              />
            ))}
          </div>
        )}
        {mode === "color" && (
          <div className="sws">
            <ColorPicker
              value={bg.color ?? "#1A1A1E"}
              on
              onChange={(c, phase) =>
                onBg((b) => {
                  b.color = c;
                  b.picture = null;
                  b.video = null;
                }, phase === "start")
              }
            />
            <span className="mono muted">{(bg.color ?? "#1A1A1E").toUpperCase()}</span>
          </div>
        )}
        {mode === "photo" && (
          <div className="row pic-row">
            <button className="btn sm pic on" onClick={() => void pickMenuPicture(screen)} disabled={!app}>
              {e.picture}
            </button>
            <span className="muted breakable" style={{ flex: 1 }} title={bg.picture ?? ""}>
              {bg.picture ? fileName(bg.picture) : ""}
            </span>
            {bg.picture && (
              <button className="btn sm icon" onClick={() => onBg((b) => void (b.picture = null))} aria-label={e.removePicture}>
                <XIcon />
              </button>
            )}
          </div>
        )}
        {mode === "video" && bg.video && (
          <>
            <div className="vidrow">
              <button className="btn sm pic on" onClick={() => void pickMenuVideo(screen)} disabled={!app}>
                {e.chooseVideo}
              </button>
              <span className="vname">
                <b className="breakable" title={bg.video}>
                  {fileName(bg.video)}
                </b>
                <span className="muted">{e.videoPiece(fmtTime(bg.videoStart ?? 0), fmtTime((bg.videoStart ?? 0) + secs))}</span>
              </span>
              <button className="btn sm icon" onClick={() => onBg((b) => void (b.video = null))} aria-label={e.removeVideo}>
                <XIcon />
              </button>
            </div>
            {dur > secs + 1 && (
              <div className="row slider-row">
                <span className="muted">{e.videoStart}</span>
                <Range min={0} max={Math.floor(dur - secs)} value={Math.min(bg.videoStart ?? 0, Math.floor(dur - secs))} onChange={(v, first) => onBg((b) => void (b.videoStart = v), first)} />
              </div>
            )}
            <label className="check-row">
              <input type="checkbox" checked={bg.smooth ?? true} onChange={(x) => onBg((b) => void (b.smooth = x.target.checked))} />
              <span>{e.smoothLoop}</span>
            </label>
            <div className="row slider-row">
              <span className="muted">{e.sound}</span>
              <Seg<"off" | "on"> value={bg.sound ? "on" : "off"} options={["off", "on"]} names={{ off: e.soundOff, on: e.soundVideo }} onChange={(v) => onBg((b) => void (b.sound = v === "on"))} />
            </div>
          </>
        )}
        <label className="row slider">
          <span className="muted">{e.dim}</span>
          <input
            type="range"
            min={0}
            max={80}
            step={1}
            value={bg.dim}
            style={{ "--p": `${(bg.dim / 80) * 100}%` } as CSSProperties}
            onPointerDown={() => onBg(() => {}, true)}
            onKeyDown={() => onBg(() => {}, true)}
            onChange={(x) => onBg((b) => void (b.dim = Number(x.target.value)), false)}
          />
          <span className="mono muted">{bg.dim}%</span>
        </label>
      </div>
      <div className="field">
        <span className="flabel">{e.animOnTop}</span>
        <div className="anims">
          {ANIMS.map((a) => (
            <button key={a} className={`anim ${anim === a ? "on" : ""}`} aria-pressed={anim === a} onClick={() => onBg((b) => void (b.anim = a))}>
              {e.anims[a]}
            </button>
          ))}
        </div>
        <span className="muted small">{e.animHint}</span>
        {bgMoving(bg) && (
          <div className="row slider-row">
            <span className="muted">{e.loopLen}</span>
            <Range min={5} max={30} value={secs} unit=" s" onChange={(v, first) => onBg((b) => void (b.loopSecs = v), first)} />
          </div>
        )}
      </div>
    </>
  );
}

/** Шаблони меню: 8 карток; вибір переставляє написи й кнопки в розкладку шаблону. */
function TemplateGrid({ design }: { design: MenuDesign }) {
  return (
    <div className="field">
      <span className="flabel">{e.template}</span>
      <div className="tpls">
        {TEMPLATES.map((tp) => (
          <button
            key={tp.key}
            className={`tpl ${design.template === tp.key ? "on" : ""}`}
            aria-pressed={design.template === tp.key}
            onClick={() => editDesign((d) => applyTemplate(d, tp.key as TemplateKey))}
          >
            <img src={templatePic(tp.key)} alt="" draggable={false} />
            <span>{tp.name}</span>
          </button>
        ))}
      </div>
      <span className="muted small">{e.templateHint}</span>
    </div>
  );
}

const imgCache = new Map<string, HTMLImageElement>();
function img(src: string): HTMLImageElement {
  let i = imgCache.get(src);
  if (!i) {
    i = new Image();
    i.src = src;
    if (imgCache.size > 200) imgCache.clear();
    imgCache.set(src, i);
  }
  return i;
}

/** Рухоме меню на полотні: фон (кадри свого відео) + анімація + написи, як на диску. */
function MotionCanvas({
  m,
  bg,
  playing,
  t,
  onT,
}: {
  m: NonNullable<MenuPreview["motion"]>;
  bg: Bg;
  playing: boolean;
  t: number;
  onT: (t: number) => void;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const mix = useRef<HTMLCanvasElement | null>(null);
  const video = useRef<HTMLVideoElement | null>(null);
  const secs = Math.min(30, Math.max(5, bg.loopSecs ?? 15));
  const motion = useMemo(
    () => ({ anim: bg.anim ?? "none", highlight: m.highlight, light: !bg.picture && !bg.video && !bg.color && isLightPreset(bg.preset), secs }),
    [bg.anim, bg.picture, bg.video, bg.color, bg.preset, m.highlight, secs],
  );
  const tRef = useRef(t);
  tRef.current = t;

  const paint = useCallback(
    (tt: number) => {
      const c = ref.current;
      if (!c) return;
      const g = c.getContext("2d");
      if (!g) return;
      g.setTransform(c.width / W, 0, 0, c.height / H, 0, 0);
      let base: CanvasImageSource | null = img(m.base);
      if (m.videoUrl && video.current && video.current.readyState >= 2) base = video.current;
      else if (m.frames.length) {
        // Кадри свого відео (4 на секунду) плавно змішуємо між собою.
        const f = (tt * m.fps) % m.frames.length;
        const i0 = Math.floor(f);
        const k = f - i0;
        const a = img(m.frames[i0]);
        const b = img(m.frames[(i0 + 1) % m.frames.length]);
        mix.current ??= Object.assign(document.createElement("canvas"), { width: 360, height: 270 });
        const mg = mix.current.getContext("2d");
        if (mg && a.complete) {
          mg.globalAlpha = 1;
          mg.drawImage(a, 0, 0, 360, 270);
          if (b.complete) {
            mg.globalAlpha = k;
            mg.drawImage(b, 0, 0, 360, 270);
          }
          base = mix.current;
        }
      }
      composeFrame(g, base, img(m.overlay), bg.dim, motion, (tt % secs) / secs, Math.floor(tt * 25));
    },
    [m, bg.dim, motion, secs],
  );

  // Перемалювати, коли змінилися шари, і коли догрузилися картинки.
  useEffect(() => {
    const srcs = [m.base, m.overlay, ...m.frames.slice(0, 2)];
    let left = srcs.length;
    const done = () => {
      left -= 1;
      if (left <= 0) paint(tRef.current);
    };
    for (const sr of srcs) {
      const i = img(sr);
      if (i.complete) done();
      else i.addEventListener("load", done, { once: true });
    }
    paint(tRef.current);
  }, [m, paint]);

  // Своє відео в браузері (перегляд без програми): грає прямо з файлу.
  useEffect(() => {
    if (!m.videoUrl) return;
    const v = document.createElement("video");
    v.muted = true;
    v.playsInline = true;
    v.src = m.videoUrl;
    v.addEventListener("loadeddata", () => paint(tRef.current));
    video.current = v;
    return () => {
      v.pause();
      video.current = null;
    };
  }, [m.videoUrl, paint]);

  useEffect(() => {
    if (!playing) {
      const v = video.current;
      if (v) {
        v.pause();
        v.currentTime = (bg.videoStart ?? 0) + (t % secs);
      }
      paint(t);
      return;
    }
    let raf = 0;
    let last = performance.now();
    let cur = tRef.current;
    const v = video.current;
    if (v) {
      v.currentTime = (bg.videoStart ?? 0) + (cur % secs);
      void v.play().catch(() => {});
    }
    const tick = (now: number) => {
      cur = (cur + (now - last) / 1000) % secs;
      last = now;
      if (v && v.currentTime > (bg.videoStart ?? 0) + secs) v.currentTime = bg.videoStart ?? 0;
      paint(cur);
      onT(cur);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, paint, secs]);

  useEffect(() => {
    if (!playing) paint(t);
  }, [t, playing, paint]);

  return <canvas ref={ref} width={W * 2} height={H * 2} className="motion" />;
}

/** Смужка під полотном: грати петлю, повзунок часу. */
function LoopBar({ secs, t, playing, frames, onPlay, onT }: { secs: number; t: number; playing: boolean; frames: boolean; onPlay: () => void; onT: (v: number) => void }) {
  return (
    <div className="loopbar">
      <button className="playbtn" onClick={onPlay} aria-label={playing ? e.pauseLoop : e.playLoop} title={playing ? e.pauseLoop : e.playLoop}>
        {playing ? (
          <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
            <rect x="3" y="2" width="3" height="10" rx="1" fill="currentColor" />
            <rect x="8" y="2" width="3" height="10" rx="1" fill="currentColor" />
          </svg>
        ) : (
          <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
            <path d="M4 2 L12 7 L4 12 Z" fill="currentColor" />
          </svg>
        )}
      </button>
      <input
        type="range"
        min={0}
        max={secs}
        step={0.05}
        value={t % secs}
        style={{ "--p": `${((t % secs) / secs) * 100}%` } as CSSProperties}
        onChange={(x) => onT(Number(x.target.value))}
        aria-label={e.loopLen}
      />
      <span className="mono">
        {fmtTime(t % secs)} / {fmtTime(secs)}
      </span>
      <span className="muted">{e.loops}</span>
      {frames && <span className="muted small note">{e.framesNote}</span>}
    </div>
  );
}

/** Повзунок у стилі програми; `first` — перша зміна за один рух (для «Undo» одним кроком). */
function Range({ min, max, value, unit = "", onChange }: { min: number; max: number; value: number; unit?: string; onChange: (v: number, first: boolean) => void }) {
  const first = useRef(true);
  return (
    <label className="row slider">
      <input
        type="range"
        min={min}
        max={max}
        step={1}
        value={value}
        style={{ "--p": `${((value - min) / (max - min)) * 100}%` } as CSSProperties}
        onPointerDown={() => (first.current = true)}
        onKeyDown={() => (first.current = true)}
        onChange={(x) => {
          onChange(Number(x.target.value), first.current);
          first.current = false;
        }}
      />
      <span className="mono muted">
        {Math.round(value)}
        {unit}
      </span>
    </label>
  );
}

function ScreenPanel({
  design,
  screenId,
  menuOn,
  after,
  app,
  onBg,
  onDelete,
}: {
  design: MenuDesign;
  screenId: string;
  menuOn: boolean;
  after: "menu" | "next";
  app: boolean;
  onBg: OnBg;
  onDelete: (id: string) => void;
}) {
  const sc = design.screens.find((x) => x.id === screenId) ?? design.screens[0];
  const main = sc.id === "main";
  return (
    <>
      <h2>{main ? e.screen : sc.name}</h2>
      {main && (
        <div className="seg full">
          <button className={menuOn ? "on" : ""} onClick={() => update({ menuOn: true })}>
            {e.showMenu}
          </button>
          <button className={!menuOn ? "on" : ""} onClick={() => update({ menuOn: false })}>
            {e.noMenu}
          </button>
        </div>
      )}
      {menuOn && (
        <>
          {!main && (
            <Field label={e.screenName}>
              <input
                className="inp"
                value={sc.name}
                onChange={(x) =>
                  editDesign((d) => {
                    const q = d.screens.find((y) => y.id === sc.id);
                    if (q) q.name = x.target.value;
                    return d;
                  })
                }
              />
            </Field>
          )}
          <span className="muted">{e.selectHint}</span>
          {main && <TemplateGrid design={design} />}
          <BgField bg={sc.bg} app={app} onBg={onBg} screen={sc.id} />
          <LookCard design={design} />
          <Field label={e.after}>
            <Seg<"menu" | "next">
              value={after}
              options={["menu", "next"]}
              names={{ menu: e.afterMenu, next: e.afterNext }}
              onChange={(a) => update({ menuAfter: a })}
            />
          </Field>
          {main && (
            <label className="check-row">
              <input type="checkbox" checked={design.chapterMenus} onChange={(x) => editDesign((d) => ({ ...d, chapterMenus: x.target.checked }))} />
              <span>
                {e.chapterMenusOn} <span className="muted">· {e.chapterMenusHint}</span>
              </span>
            </label>
          )}
          {!main && (
            <button className="btn sm" onClick={() => onDelete(sc.id)}>
              {e.deleteScreen}
            </button>
          )}
        </>
      )}
    </>
  );
}

function PickerPanel({ design, app, onBg, videos }: { design: MenuDesign; app: boolean; onBg: OnBg; videos: Video[] }) {
  return (
    <>
      <h2>{e.tabPicker}</h2>
      <span className="muted">{e.pickerHint}</span>
      <Field label={e.pickerTitle}>
        <input
          className="inp"
          value={design.chapters.pickerTitle}
          onChange={(x) => editDesign((d) => ({ ...d, chapters: { ...d.chapters, pickerTitle: x.target.value } }))}
        />
      </Field>
      <Field label={e.pickerButtons}>
        <Seg<"t" | "p">
          value={design.chapters.pickerPictures ? "p" : "t"}
          options={["t", "p"]}
          names={{ t: e.pickerText, p: e.pickerPics }}
          onChange={(v) => editDesign((d) => ({ ...d, chapters: { ...d.chapters, pickerPictures: v === "p" } }))}
        />
      </Field>
      {design.chapters.pickerPictures && (
        <>
          <FrameField design={design} picker />
          <div className="field">
            <span className="flabel">{e.videoPictures}</span>
            {videos.map((v) => (
              <div key={v.id} className="vthumb">
                <span className="breakable">{videoLabel(v)}</span>
                <ThumbSrcEditor
                  src={v.menuThumb ?? null}
                  defaultAt={Math.min(v.duration, v.duration * 0.1 + 2)}
                  duration={v.duration}
                  onChange={(x) => setMenuThumb(v.id, x ?? undefined)}
                />
              </div>
            ))}
          </div>
        </>
      )}
      <BgField bg={design.chapters.bg} app={app} onBg={onBg} screen={null} />
      <span className="muted">{e.layoutShared}</span>
    </>
  );
}

/** Вид рамки кадрів (спільний для меню глав і меню вибору відео). */
const FRAMES: Frame[] = ["rounded", "square", "circle", "photo"];

function FrameField({ design, picker = false }: { design: MenuDesign; picker?: boolean }) {
  const slots = (picker ? design.chapters.pickerSlots : design.chapters.slots) ?? [];
  const key = picker ? "pickerSlots" : "slots";
  return (
    <>
      <Field label={e.frame}>
        <Seg<Frame>
          value={design.chapters.frame === "oval" ? "circle" : (design.chapters.frame ?? "rounded")}
          options={FRAMES}
          names={e.frames}
          onChange={(f) => editDesign((d) => ({ ...d, chapters: { ...d.chapters, frame: f } }))}
        />
      </Field>
      {slots.some(Boolean) ? (
        <button className="btn sm" style={{ alignSelf: "flex-start" }} onClick={() => editDesign((d) => ({ ...d, chapters: { ...d.chapters, [key]: [] } }))}>
          {e.resetPlaces}
        </button>
      ) : (
        <span className="muted">{e.placesHint}</span>
      )}
    </>
  );
}

/** Звідки кадр: автоматично, свій момент із відео або своя картинка. */
function ThumbSrcEditor({
  src,
  defaultAt,
  duration,
  onChange,
}: {
  src: ThumbSrc | null;
  defaultAt: number;
  duration: number;
  onChange: (s: ThumbSrc | null) => void;
}) {
  const mode: "auto" | "at" | "pic" = src?.picture ? "pic" : src?.at !== undefined ? "at" : "auto";
  const [bad, setBad] = useState(false);
  return (
    <div className="tsrc">
      <Seg<"auto" | "at" | "pic">
        value={mode}
        options={["auto", "at", "pic"]}
        names={{ auto: e.thumbAuto, at: e.thumbMoment, pic: e.thumbPicture }}
        onChange={(m) => {
          if (m === "auto") onChange(null);
          if (m === "at") onChange({ at: src?.at ?? defaultAt });
          if (m === "pic") void pickImage().then((p) => p && onChange({ picture: p }));
        }}
      />
      {mode === "at" && (
        <input
          key={src?.at}
          className={`inp mono time ${bad ? "bad" : ""}`}
          defaultValue={fmtTime(src?.at ?? defaultAt)}
          title={e.thumbAtHint}
          aria-label={e.thumbAtHint}
          onBlur={(x) => {
            const v = parseTime(x.target.value);
            if (v === null || v < 0 || v > duration) return setBad(true);
            setBad(false);
            onChange({ at: v });
          }}
          onKeyDown={(x) => x.key === "Enter" && (x.target as HTMLInputElement).blur()}
        />
      )}
      {mode === "pic" && src?.picture && (
        <span className="row" style={{ gap: 6, flexWrap: "nowrap" }}>
          <span className="muted breakable" style={{ flex: 1 }} title={src.picture}>
            {fileName(src.picture)}
          </span>
          <button className="btn sm" onClick={() => void pickImage().then((p) => p && onChange({ picture: p }))}>
            {e.choosePicture}
          </button>
        </span>
      )}
    </div>
  );
}

function ChapterPanel({ design, video, app, onBg }: { design: MenuDesign; video: Video; app: boolean; onBg: OnBg }) {
  const marks = videoMarks(video);
  const names = video.chapterNames ?? [];
  const thumbs = video.chapterThumbs ?? [];
  const [bad, setBad] = useState<number | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const custom = !!video.marks?.length;
  const setTime = (i: number, text: string) => {
    const v = parseTime(text);
    if (v === null || v <= 0 || v >= video.duration - 2) {
      setBad(i);
      return;
    }
    setBad(null);
    const m = [...marks];
    m[i] = v;
    // Назви йдуть за своїми главами, коли порядок змінюється.
    const pairs = m.map((at, k) => ({ at, name: names[k] ?? "", th: thumbs[k] ?? null })).sort((a, b) => a.at - b.at);
    setChapterMarks(
      video.id,
      pairs.map((p) => p.at),
      pairs.map((p) => p.name),
      pairs.map((p) => p.th),
    );
  };
  const removeAt = (i: number) =>
    setChapterMarks(
      video.id,
      marks.filter((_, k) => k !== i),
      names.filter((_, k) => k !== i),
      thumbs.filter((_, k) => k !== i),
    );
  const addOne = () => {
    // Нова глава — посередині найдовшого проміжку.
    const ends = [...marks, video.duration];
    let at = 0;
    let gap = 0;
    for (let k = 0; k < marks.length; k++) if (ends[k + 1] - ends[k] > gap) [gap, at] = [ends[k + 1] - ends[k], Math.floor(ends[k] + (ends[k + 1] - ends[k]) / 2)];
    if (gap < 4) return;
    const pairs = [...marks.map((m, k) => ({ at: m, name: names[k] ?? "", th: thumbs[k] ?? null })), { at, name: "", th: null }].sort((a, b) => a.at - b.at);
    setChapterMarks(
      video.id,
      pairs.map((p) => p.at),
      pairs.map((p) => p.name),
      pairs.map((p) => p.th),
    );
  };
  const t4 = design.chapters;
  const setTpl = (fn: (c: MenuDesign["chapters"]) => void) =>
    editDesign((d) => {
      fn(d.chapters);
      return d;
    });
  return (
    <>
      <h2>{e.chapterMenu}</h2>
      <Field label={e.video}>
        <span>
          {videoLabel(video)} <span className="muted mono">· {fmtTime(video.duration)}</span>
        </span>
      </Field>
      <div className="field">
        <div className="row" style={{ justifyContent: "space-between" }}>
          <span className="flabel">{e.chapters}</span>
          <button className={`link ${custom ? "" : "on"}`} onClick={() => setChapterMarks(video.id, undefined, names)} disabled={!custom}>
            {e.every5}
          </button>
        </div>
        <div className="chlist">
          {marks.map((m, i) => (
            <div className="chrow" key={`${i}-${m}`}>
              <span className="mono muted n">{i + 1}</span>
              <input
                className={`inp mono time ${bad === i ? "bad" : ""}`}
                defaultValue={fmtTime(m)}
                disabled={i === 0}
                aria-label={e.chapterTime(i + 1)}
                onBlur={(x) => i > 0 && x.target.value !== fmtTime(m) && setTime(i, x.target.value)}
                onKeyDown={(x) => x.key === "Enter" && (x.target as HTMLInputElement).blur()}
              />
              <input
                className="inp"
                placeholder={e.chapterName}
                value={names[i] ?? ""}
                onChange={(x) => {
                  const n = [...names];
                  while (n.length < marks.length) n.push("");
                  n[i] = x.target.value;
                  setChapterNames(video.id, n);
                }}
              />
              {t4.pictures && (
                <button
                  className={`btn sm x ${thumbs[i] ? "on" : ""}`}
                  aria-label={e.thumbFor(i + 1)}
                  title={e.thumbFor(i + 1)}
                  aria-expanded={open === i}
                  onClick={() => setOpen(open === i ? null : i)}
                >
                  <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
                    <rect x="1.5" y="2.5" width="11" height="9" rx="1.5" />
                    <path d="M2.5 10l3-3 2.5 2.5 1.5-1.5 2 2" strokeLinejoin="round" />
                  </svg>
                </button>
              )}
              <button className="btn sm icon x" aria-label={e.removeChapter(i + 1)} disabled={i === 0} onClick={() => removeAt(i)}>
                <XIcon />
              </button>
              {open === i && t4.pictures && (
                <div className="chthumb">
                  <ThumbSrcEditor
                    src={thumbs[i] ?? null}
                    defaultAt={m + 2 < video.duration - 2 ? m + 2 : m}
                    duration={video.duration}
                    onChange={(x) => setChapterThumb(video.id, i, x)}
                  />
                </div>
              )}
            </div>
          ))}
        </div>
        {bad !== null && <span className="warn-text">{e.badTime}</span>}
        <button className="btn sm dashed" onClick={addOne}>
          {e.addChapter}
        </button>
      </div>
      <Field label={e.perPage}>
        <Seg<"4" | "6" | "9">
          value={String(t4.perPage) as "4" | "6" | "9"}
          options={["4", "6", "9"]}
          names={{ "4": "4", "6": "6", "9": "9" }}
          onChange={(v) => setTpl((c) => void (c.perPage = Number(v) as 4 | 6 | 9))}
        />
      </Field>
      <Field label={e.pictures}>
        <Seg<"y" | "n">
          value={t4.pictures ? "y" : "n"}
          options={["y", "n"]}
          names={{ y: e.picFrames, n: e.picNone }}
          onChange={(v) => setTpl((c) => void (c.pictures = v === "y"))}
        />
      </Field>
      {t4.pictures && <FrameField design={design} />}
      <Field label={e.buttonText}>
        <Seg<"number" | "names">
          value={t4.labels}
          options={["number", "names"]}
          names={{ number: e.textNumber, names: e.textNames }}
          onChange={(v) => setTpl((c) => void (c.labels = v))}
        />
      </Field>
      <BgField bg={t4.bg} app={app} onBg={onBg} screen={null} />
      <span className="muted">
        {e.layoutShared} {e.gridHint}
      </span>
    </>
  );
}
