// Етап 4: повний редактор меню. Полотно показує той самий малюнок, що піде на диск
// (його малює Rust-частина); поверх нього — рамки елементів, які можна тягнути й масштабувати.
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { t } from "../i18n";
import { inApp, menuPreview, type MenuItem, type MenuPreview, type Problem } from "../lib/api";
import { pickMenuPicture, setChapterMarks, setChapterNames } from "../lib/actions";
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
  type Act,
  type Align,
  type Bg,
  type El,
  type Icon,
  type Look,
  type MenuDesign,
} from "../lib/menuDesign";
import type { View } from "../components/Sidebar";
import { Status } from "../components/Status";
import { problemText } from "./menuText";

const e = t.pages.editor;

/** Мініатюри фонів — ті самі кольори, що малює src-tauri/menu. */
const PRESET_CSS: Record<string, string> = {
  night: "radial-gradient(circle at 86% 92%, rgba(174,255,0,.32), transparent 75%), linear-gradient(135deg, #0B0C0E, #101614)",
  graphite: "radial-gradient(circle at 15% 10%, rgba(255,255,255,.08), transparent 70%), linear-gradient(#2E2E35, #141416)",
  ocean: "radial-gradient(circle at 85% 90%, rgba(61,217,255,.28), transparent 75%), linear-gradient(#0B3A5E, #06121F)",
  forest: "radial-gradient(circle at 85% 90%, rgba(46,230,166,.24), transparent 75%), linear-gradient(#0F3B2B, #07140F)",
  plum: "radial-gradient(circle at 85% 90%, rgba(255,107,213,.22), transparent 75%), linear-gradient(#3B1442, #120616)",
};

type Box = { x: number; y: number; w: number; h: number };
type Corner = "tl" | "tr" | "bl" | "br";
type Drag = {
  id: string;
  mode: "move" | Corner;
  sx: number;
  sy: number;
  box: Box;
  /** Поточний прямокутник під час перетягування. */
  now: Box;
  moved: boolean;
};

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

export function MenuPage({ onGo }: { onGo: (v: View) => void }) {
  const s = useStore((x) => x);
  const app = inApp();
  const design = menuDesign(s);
  const videos = readyVideos(s);
  const spec = menuSpec(s);
  const key = JSON.stringify(spec);

  const [tab, setTab] = useState("s:main");
  const [sel, setSel] = useState<string | null>(null);
  const [remote, setRemote] = useState(false);
  const [rsel, setRsel] = useState(0);
  const [pressed, setPressed] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [pv, setPv] = useState<MenuPreview | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [snap, setSnap] = useState(true);
  const [safe, setSafe] = useState(true);
  const [dd, setDd] = useState(false);
  const [help, setHelp] = useState(false);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [guides, setGuides] = useState<{ v: number[]; h: number[] }>({ v: [], h: [] });
  const cv = useRef<HTMLDivElement>(null);

  // Що зараз відкрито: екран чи шаблон меню глав (сторінки глав і меню вибору відео).
  const screen = tab.startsWith("s:") ? (design.screens.find((x) => `s:${x.id}` === tab) ?? design.screens[0]) : null;
  const els: El[] = screen ? screen.elements : design.chapters.elements;
  const selEl = els.find((x) => x.id === sel) ?? null;
  const page = pv?.page ?? null;

  const items = page?.items ?? [];
  const selBtn = remote ? rsel : (items.find((i) => i.el === sel && i.button !== null)?.button ?? 0);

  useEffect(() => {
    if (!spec) {
      setPv(null);
      return;
    }
    let live = true;
    const timer = setTimeout(() => {
      menuPreview(spec, tab, selBtn, pressed)
        .then((r) => {
          if (!live) return;
          setPv(r);
          setErr(null);
          if (r.page.key !== tab) setTab(r.page.key);
          const bad = r.problems.find((p) => p.blocks);
          update({ menuStatus: { pages: r.pages.length, blocking: bad ? problemText(bad) : null } });
        })
        .catch((x) => live && setErr(String(x)));
    }, 50);
    return () => {
      live = false;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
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
  const editBg = (fn: (bg: Bg) => void) =>
    editDesign((d) => {
      const sc = screen ? d.screens.find((x) => x.id === screen.id) : null;
      fn(sc ? sc.bg : d.chapters.bg);
      return d;
    });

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
  const removeEl = (id: string) => {
    const x = els.find((q) => q.id === id);
    if (!x || x.role) return;
    editEls((list) => list.filter((q) => q.id !== id));
    setSel(null);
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
    setSel(null);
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
    const sc = newScreen(e.newMenuName(design.screens.length), design.screens[0].bg);
    editDesign((d) => ({ ...d, screens: [...d.screens, sc] }));
    go(`s:${sc.id}`);
  };
  const deleteScreen = (id: string) => {
    editDesign((d) => {
      d.screens = d.screens.filter((x) => x.id !== id);
      for (const sc of d.screens)
        for (const el of sc.elements) if (el.action.type === "menu" && el.action.screen === id) el.action = { type: "none" };
      return d;
    });
    go("s:main");
  };

  // ── Полотно: перетягування, масштаб, прилипання ───────
  const toFrame = (ev: { clientX: number; clientY: number }) => {
    const r = cv.current!.getBoundingClientRect();
    return { x: ((ev.clientX - r.left) / r.width) * W, y: ((ev.clientY - r.top) / r.height) * H };
  };
  const boxes = items.filter((i) => i.el && i.kind !== "grid" && !(drag && i.el === drag.id));

  const snapMove = (b: Box, alt: boolean): { b: Box; v: number[]; h: number[] } => {
    if (!snap || alt) return { b, v: [], h: [] };
    const xs = [SAFE.x, SAFE.x + SAFE.w, W / 2, ...boxes.flatMap((o) => [o.x, o.x + o.w / 2, o.x + o.w])];
    const ys = [SAFE.y, SAFE.y + SAFE.h, H / 2, ...boxes.flatMap((o) => [o.y, o.y + o.h / 2, o.y + o.h])];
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
    setSel(it.el);
    const p = toFrame(ev);
    const box = { x: it.x, y: it.y, w: it.w, h: it.h };
    cv.current?.setPointerCapture(ev.pointerId);
    setDrag({ id: it.el, mode, sx: p.x, sy: p.y, box, now: box, moved: false });
  };

  const onMove = (ev: PointerEvent) => {
    if (!drag) return;
    const p = toFrame(ev);
    const dx = p.x - drag.sx;
    const dy = p.y - drag.sy;
    const b = drag.box;
    if (drag.mode === "move") {
      const r = snapMove({ ...b, x: b.x + dx, y: b.y + dy }, ev.altKey);
      setGuides({ v: r.v, h: r.h });
      setDrag({ ...drag, now: r.b, moved: drag.moved || Math.abs(dx) + Math.abs(dy) > 1 });
      return;
    }
    const isGrid = drag.id === "grid";
    const isBar = els.find((x) => x.id === drag.id)?.kind === "bar";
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
    const now = { x: left ? b.x + b.w - w : b.x, y: top ? b.y + b.h - h : b.y, w, h };
    setDrag({ ...drag, now, moved: true });
  };

  const endDrag = () => {
    if (!drag) return;
    setGuides({ v: [], h: [] });
    const d = drag;
    setDrag(null);
    if (!d.moved) return;
    const { box: b, now: n } = d;
    if (d.id === "grid") {
      editDesign((x) => {
        x.chapters.grid = { x: round(n.x), y: round(n.y), w: round(n.w), h: round(n.h) };
        return x;
      });
      return;
    }
    editEl(d.id, (el) => {
      if (d.mode !== "move") {
        const k = el.kind === "bar" ? n.w / b.w : n.h / b.h;
        el.size = round(Math.min(el.kind === "bar" ? 576 : 140, Math.max(el.kind === "bar" ? 4 : 8, el.size * k)));
      }
      el.x = round(anchorX(el.align, n.x, n.w));
      el.y = round(n.y);
    });
  };

  const nudge = (dx: number, dy: number) => {
    if (!sel) return;
    if (sel === "grid")
      editDesign((x) => {
        x.chapters.grid.x += dx;
        x.chapters.grid.y += dy;
        return x;
      });
    else
      editEl(sel, (el) => {
        el.x = round(el.x + dx);
        el.y = round(el.y + dy);
      });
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
    if (arrows[ev.key] && sel) {
      ev.preventDefault();
      nudge(...arrows[ev.key]);
    } else if ((ev.key === "Delete" || ev.key === "Backspace") && sel) {
      ev.preventDefault();
      removeEl(sel);
    } else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "z") {
      ev.preventDefault();
      undoDesign();
    } else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "d" && sel) {
      ev.preventDefault();
      duplicate(sel);
    } else if (ev.key === "Escape") {
      setSel(null);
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
  for (const k of ["overlap", "noButtons", "tooManyButtons"] as const) {
    const p = firstOf(k);
    if (p) issues.push({ text: problemText(p), fix: () => goProblem(p), fixLabel: e.show });
  }
  if (missing.length && videos.length)
    issues.push({ text: e.chkNoButtonFor(missing.map((v) => videoLabel(v)).join(", ")), fix: addMissing, fixLabel: e.addButtons });
  passed.push(e.chkColors(design.look === "plate" ? 4 : 2));
  const lower = (x: string) => x.charAt(0).toLowerCase() + x.slice(1);

  // ── Розмітка ──────────────────────────────────────────
  const tabs: { key: string; label: string; on: boolean; onClick: () => void; chevron?: boolean; dd?: boolean }[] = [
    ...design.screens.map((sc, i) => ({
      key: `s:${sc.id}`,
      label: i === 0 ? e.tabMain : sc.name,
      on: tab === `s:${sc.id}`,
      onClick: () => go(`s:${sc.id}`),
    })),
  ];
  if (hasPicker) tabs.push({ key: "picker", label: e.tabPicker, on: tab === "picker", onClick: () => go("picker") });
  if (chapterVideos.length) {
    const v = curChapter?.video ?? (chapterVideos.find((c) => c.video === lastVideo) ?? chapterVideos[0]).video;
    tabs.push({
      key: "chapters",
      label: e.tabChapters(labelOf(v)),
      on: !!curChapter,
      onClick: () => (curChapter && chapterVideos.length > 1 ? setDd(!dd) : goChapters()),
      chevron: chapterVideos.length > 1,
      dd: true,
    });
  }

  const shown = (it: MenuItem): Box => (drag && it.el === drag.id ? drag.now : { x: it.x, y: it.y, w: it.w, h: it.h });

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
              setSel(null);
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
                <span key={x.key} className="etab-wrap">
                  <button role="tab" aria-selected={x.on} className={`etab ${x.on ? "on" : ""} ${i === 0 ? "first" : ""}`} onClick={x.onClick}>
                    <span>{x.label}</span>
                    {x.chevron && (
                      <svg className="chev" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
                        <path d="M2.5 4.5L6 8l3.5-3.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    )}
                  </button>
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
                      <button className="btn sm" onClick={() => add("text")}>
                        {e.addText}
                      </button>
                      <button className="btn sm" onClick={() => add("button")}>
                        {e.addButton}
                      </button>
                      <button className="btn sm" onClick={undoDesign} disabled={!canUndo()} title={e.undoTip}>
                        {e.undo}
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
                  <span className="muted mono">{e.tvTech(s.standard)}</span>
                  {!remote && (
                    <>
                      <button className={`btn sm tg ${snap ? "on" : ""}`} aria-pressed={snap} onClick={() => setSnap(!snap)}>
                        {e.snap}
                      </button>
                      <button className={`btn sm tg ${safe ? "on" : ""}`} aria-pressed={safe} onClick={() => setSafe(!safe)}>
                        {e.safe}
                      </button>
                    </>
                  )}
                </div>

                <div
                  className={`tv ed ${remote ? "remote" : ""}`}
                  ref={cv}
                  tabIndex={0}
                  role="application"
                  aria-label={remote ? e.remoteHint : e.editHint}
                  onKeyDown={onKey}
                  onPointerMove={onMove}
                  onPointerUp={endDrag}
                  onPointerCancel={endDrag}
                  onPointerDown={() => {
                    if (!remote) setSel(null);
                  }}
                >
                  {pv?.png ? <img src={pv.png} alt="" draggable={false} /> : <span className="muted tv-note">{!app ? e.browserOnly : e.loading}</span>}
                  {!remote && safe && <div className="safe" style={pct(SAFE)} />}
                  {guides.v.map((x) => (
                    <div key={`v${x}`} className="guide v" style={{ left: `${(x / W) * 100}%` }} />
                  ))}
                  {guides.h.map((y) => (
                    <div key={`h${y}`} className="guide h" style={{ top: `${(y / H) * 100}%` }} />
                  ))}
                  {items
                    .filter((it) => (remote ? it.button !== null : !!it.el))
                    .map((it, i) => {
                      const on = remote ? it.button === rsel : it.el === sel;
                      return (
                        <div
                          key={`${it.el ?? "b"}-${i}`}
                          className={`hb ${it.kind} ${on ? "sel" : ""}`}
                          style={pct(shown(it))}
                          title={it.label}
                          onPointerDown={(ev) => startDrag(ev, it, "move")}
                          onDoubleClick={() => remote && it.button !== null && press(it.button)}
                        >
                          {on &&
                            !remote &&
                            (["tl", "tr", "bl", "br"] as Corner[]).map((c) => (
                              <i key={c} className={`h ${c}`} onPointerDown={(ev) => startDrag(ev, it, c)} />
                            ))}
                        </div>
                      );
                    })}
                </div>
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
        </div>

        <section className="card props">
          {!s.menuOn || (screen && !selEl) ? (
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
              boxW={items.find((i) => i.el === selEl.id)?.w ?? null}
              design={design}
              videos={videos}
              chapterVideos={chapterVideos.map((c) => c.video)}
              screenId={screen?.id ?? null}
              onEdit={(fn) => editEl(selEl.id, fn)}
              onCopy={() => duplicate(selEl.id)}
              onDelete={() => removeEl(selEl.id)}
            />
          ) : tab === "picker" ? (
            <PickerPanel design={design} app={app} onBg={editBg} />
          ) : (
            curChapter &&
            videos[curChapter.video] && <ChapterPanel design={design} video={videos[curChapter.video]} app={app} onBg={editBg} />
          )}
          {s.menuOn && selEl?.kind === "button" && <LookCard design={design} />}
          <button className="btn acc next" onClick={() => onGo("burn")}>
            {e.next}
          </button>
        </section>
      </div>
    </>
  );
}

// ── Права панель ────────────────────────────────────────

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="field">
      <span className="flabel">{label}</span>
      {children}
    </div>
  );
}

function Seg<T extends string>({ value, options, onChange, names }: { value: T; options: T[]; onChange: (v: T) => void; names: Record<T, string> }) {
  return (
    <div className="seg full">
      {options.map((o) => (
        <button key={o} className={value === o ? "on" : ""} onClick={() => onChange(o)}>
          {names[o]}
        </button>
      ))}
    </div>
  );
}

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
}: {
  el: El;
  boxW: number | null;
  design: MenuDesign;
  videos: Video[];
  chapterVideos: number[];
  screenId: string | null;
  onEdit: (fn: (el: El) => void) => void;
  onCopy: () => void;
  onDelete: () => void;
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
            <select className="inp" value={cur} onChange={(x) => onEdit((q) => void (q.action = parseAct(x.target.value)))}>
              {opts.map(([v, n]) => (
                <option key={v} value={v}>
                  {n}
                </option>
              ))}
            </select>
          </Field>
        ))}
      {el.kind !== "bar" ? (
        <div className="two">
          <Field label={e.font}>
            <select className="inp" value={el.font} onChange={(x) => onEdit((q) => void (q.font = x.target.value as El["font"]))}>
              {FONTS.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label={e.size}>
            <input
              className="inp mono"
              type="number"
              min={8}
              max={140}
              value={Math.round(el.size)}
              onChange={(x) => onEdit((q) => void (q.size = Math.max(8, Math.min(140, Number(x.target.value) || q.size))))}
            />
          </Field>
        </div>
      ) : (
        <Field label={e.width}>
          <input
            className="inp mono"
            type="number"
            min={4}
            max={576}
            value={Math.round(el.size)}
            onChange={(x) => onEdit((q) => void (q.size = Math.max(4, Math.min(576, Number(x.target.value) || q.size))))}
          />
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
          <label className="swb sm own" title={e.ownColor}>
            <input type="color" value={el.color} aria-label={e.ownColor} onChange={(x) => onEdit((q) => void (q.color = x.target.value.toUpperCase()))} />
          </label>
        </div>
      </div>
      {el.kind !== "bar" && (
        <Field label={e.align}>
          <Seg<Align>
            value={el.align}
            options={["left", "center", "right"]}
            names={e.alignNames}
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
          <input
            className="inp mono"
            type="number"
            min={0}
            max={40}
            step={0.5}
            value={el.spacing}
            onChange={(x) => onEdit((q) => void (q.spacing = Math.max(0, Math.min(40, Number(x.target.value) || 0))))}
          />
        </Field>
      )}
    </>
  );
}

function LookCard({ design }: { design: MenuDesign }) {
  const setHighlight = (c: string) =>
    editDesign((d) => {
      // Смужки кольору підсвітки змінюють колір разом із нею.
      for (const list of [...d.screens.map((x) => x.elements), d.chapters.elements])
        for (const el of list) if (el.kind === "bar" && el.color.toUpperCase() === d.highlight.toUpperCase()) el.color = c;
      d.highlight = c;
      return d;
    });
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
          <span className="muted hl-hint">{e.highlightAll}</span>
        </div>
      </div>
    </div>
  );
}

function BgField({ bg, app, onBg, screen }: { bg: Bg; app: boolean; onBg: (fn: (b: Bg) => void) => void; screen: string | null }) {
  return (
    <div className="field">
      <span className="flabel">{e.background}</span>
      <div className="sws">
        {PRESETS.map((p) => (
          <button
            key={p}
            className={`swb ${!bg.picture && bg.preset === p ? "on" : ""}`}
            style={{ background: PRESET_CSS[p] }}
            title={e.presets[p]}
            aria-label={e.presets[p]}
            aria-pressed={!bg.picture && bg.preset === p}
            onClick={() =>
              onBg((b) => {
                b.preset = p;
                b.picture = null;
              })
            }
          />
        ))}
        <button className={`btn sm pic ${bg.picture ? "on" : ""}`} onClick={() => void pickMenuPicture(screen)} disabled={!app}>
          {e.picture}
        </button>
      </div>
      {bg.picture && (
        <div className="row pic-row">
          <span className="muted breakable" style={{ flex: 1 }} title={bg.picture}>
            {fileName(bg.picture)}
          </span>
          <button className="btn sm" onClick={() => onBg((b) => void (b.picture = null))} aria-label={e.removePicture}>
            ✕
          </button>
        </div>
      )}
      <label className="row slider">
        <span className="muted">{e.dim}</span>
        <input type="range" min={0} max={80} step={5} value={bg.dim} onChange={(x) => onBg((b) => void (b.dim = Number(x.target.value)))} />
        <span className="mono muted">{bg.dim}%</span>
      </label>
    </div>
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
  onBg: (fn: (b: Bg) => void) => void;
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
            <label className="row" style={{ gap: 10 }}>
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

function PickerPanel({ design, app, onBg }: { design: MenuDesign; app: boolean; onBg: (fn: (b: Bg) => void) => void }) {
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
      <BgField bg={design.chapters.bg} app={app} onBg={onBg} screen={null} />
      <span className="muted">{e.layoutShared}</span>
    </>
  );
}

function ChapterPanel({ design, video, app, onBg }: { design: MenuDesign; video: Video; app: boolean; onBg: (fn: (b: Bg) => void) => void }) {
  const marks = videoMarks(video);
  const names = video.chapterNames ?? [];
  const [bad, setBad] = useState<number | null>(null);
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
    const pairs = m.map((at, k) => ({ at, name: names[k] ?? "" })).sort((a, b) => a.at - b.at);
    setChapterMarks(video.id, pairs.map((p) => p.at), pairs.map((p) => p.name));
  };
  const removeAt = (i: number) =>
    setChapterMarks(
      video.id,
      marks.filter((_, k) => k !== i),
      names.filter((_, k) => k !== i),
    );
  const addOne = () => {
    // Нова глава — посередині найдовшого проміжку.
    const ends = [...marks, video.duration];
    let at = 0;
    let gap = 0;
    for (let k = 0; k < marks.length; k++) if (ends[k + 1] - ends[k] > gap) [gap, at] = [ends[k + 1] - ends[k], Math.floor(ends[k] + (ends[k + 1] - ends[k]) / 2)];
    if (gap < 4) return;
    const pairs = [...marks.map((m, k) => ({ at: m, name: names[k] ?? "" })), { at, name: "" }].sort((a, b) => a.at - b.at);
    setChapterMarks(video.id, pairs.map((p) => p.at), pairs.map((p) => p.name));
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
              <button className="btn sm x" aria-label={e.removeChapter(i + 1)} disabled={i === 0} onClick={() => removeAt(i)}>
                ✕
              </button>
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
