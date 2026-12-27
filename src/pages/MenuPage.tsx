import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { t } from "../i18n";
import { inApp, menuPreview, type MenuPreview } from "../lib/api";
import { pickMenuPicture, setVideoLabel } from "../lib/actions";
import {
  HIGHLIGHTS,
  MAX_MENU_BUTTONS,
  PRESETS,
  VIDEO_COLORS,
  menuButtonCount,
  menuSpec,
  menuTitle,
  readyVideos,
  update,
  useStore,
  videoLabel,
} from "../lib/store";
import type { View } from "../components/Sidebar";
import { Status } from "../components/Status";

const e = t.pages.editor;

/** Мініатюри фонів — ті самі кольори, що малює src-tauri/menu. */
const PRESET_CSS: Record<string, string> = {
  night: "radial-gradient(circle at 86% 92%, rgba(174,255,0,.32), transparent 75%), linear-gradient(135deg, #0B0C0E, #101614)",
  graphite: "radial-gradient(circle at 15% 10%, rgba(255,255,255,.08), transparent 70%), linear-gradient(#2E2E35, #141416)",
  ocean: "radial-gradient(circle at 85% 90%, rgba(61,217,255,.28), transparent 75%), linear-gradient(#0B3A5E, #06121F)",
  forest: "radial-gradient(circle at 85% 90%, rgba(46,230,166,.24), transparent 75%), linear-gradient(#0F3B2B, #07140F)",
  plum: "radial-gradient(circle at 85% 90%, rgba(255,107,213,.22), transparent 75%), linear-gradient(#3B1442, #120616)",
};

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;

export function MenuPage({ onGo }: { onGo: (v: View) => void }) {
  const s = useStore((x) => x);
  const app = inApp();
  const videos = readyVideos(s);
  const spec = menuSpec(s);
  const count = menuButtonCount(s);
  const tooMany = count > MAX_MENU_BUTTONS;

  const [sel, setSel] = useState(0);
  const [pressed, setPressed] = useState(false);
  const [pv, setPv] = useState<MenuPreview | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [said, setSaid] = useState<string | null>(null);
  const tv = useRef<HTMLDivElement>(null);

  const key = JSON.stringify(spec);
  // Номер вибраної кнопки не може бути більшим за кількість кнопок.
  const n = pv?.buttons.length ?? 0;
  const cur = n ? Math.min(sel, n - 1) : 0;

  useEffect(() => {
    if (!spec || tooMany || !count) {
      setPv(null);
      return;
    }
    let live = true;
    const timer = setTimeout(() => {
      menuPreview(spec, cur, pressed)
        .then((r) => live && (setPv(r), setErr(null)))
        .catch((x) => live && setErr(String(x)));
    }, 60);
    return () => {
      live = false;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, cur, pressed, tooMany, count]);

  const press = (i: number) => {
    const b = pv?.buttons[i];
    if (!b) return;
    setSel(i);
    setPressed(true);
    setTimeout(() => setPressed(false), 260);
    setSaid(e.pressed(b.label));
  };

  const onKey = (ev: KeyboardEvent) => {
    const b = pv?.buttons[cur];
    if (!b) return;
    const go = { ArrowUp: b.up, ArrowDown: b.down, ArrowLeft: b.left, ArrowRight: b.right }[ev.key];
    if (go !== undefined) {
      ev.preventDefault();
      setSel(go);
      setSaid(null);
    } else if (ev.key === "Enter" || ev.key === " ") {
      ev.preventDefault();
      press(cur);
    }
  };

  const onlyPlayAll = s.menuPlayAll && !s.menuPerVideo;
  const onlyPerVideo = s.menuPerVideo && !s.menuPlayAll;

  return (
    <>
      <div className="head">
        <h1>{e.title}</h1>
      </div>
      <div className="grid editor">
        <section className="card">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <h2>{e.onTv}</h2>
            <span className="muted mono">{e.tvTech(s.standard)}</span>
          </div>
          {!spec ? (
            <div className="tv off">
              <Status kind="info" />
              <b>{e.noMenuTitle}</b>
              <span className="muted">{e.noMenuText}</span>
            </div>
          ) : (
            <>
              <div
                className="tv"
                ref={tv}
                tabIndex={0}
                role="application"
                aria-label={e.tryRemote}
                onKeyDown={onKey}
              >
                {pv?.png ? <img src={pv.png} alt="" draggable={false} /> : <span className="muted tv-note">{!app ? e.browserOnly : tooMany ? "" : e.loading}</span>}
                {pv?.buttons.map((b, i) => (
                  <button
                    key={i}
                    className="hit"
                    tabIndex={-1}
                    aria-label={b.label}
                    style={{ left: `${(b.x / 720) * 100}%`, top: `${(b.y / 540) * 100}%`, width: `${(b.w / 720) * 100}%`, height: `${(b.h / 540) * 100}%` }}
                    onClick={() => {
                      setSel(i);
                      setSaid(null);
                      tv.current?.focus();
                    }}
                    onDoubleClick={() => press(i)}
                  />
                ))}
              </div>
              {err && (
                <div className="chk">
                  <Status kind="warn" />
                  <span className="breakable">{err}</span>
                </div>
              )}
              {tooMany && (
                <div className="chk">
                  <Status kind="warn" />
                  <span>{e.tooMany(count, MAX_MENU_BUTTONS)}</span>
                </div>
              )}
              <div className="row keys">
                <kbd>↑</kbd>
                <kbd>↓</kbd>
                <kbd className="wide">{e.enter}</kbd>
                <span className="muted" style={{ flex: 1 }}>
                  {said ?? e.tryRemote}
                </span>
              </div>
              <div className="explain">
                <b>{e.whatButtons}</b>
                {s.menuPlayAll && (
                  <div>
                    <i />
                    <span>
                      <b>{e.playAll}</b> <span className="muted">· {e.doPlayAll}</span>
                    </span>
                  </div>
                )}
                {s.menuPerVideo && (
                  <div>
                    <i />
                    <span>
                      <b>{e.aVideo}</b> <span className="muted">· {s.menuAfter === "next" ? e.doVideoNext : e.doVideo}</span>
                    </span>
                  </div>
                )}
              </div>
            </>
          )}
        </section>

        <section className="card settings">
          <h2>{e.menu}</h2>
          <div className="seg full">
            <button className={s.menuOn ? "on" : ""} onClick={() => update({ menuOn: true })}>
              {e.showMenu}
            </button>
            <button className={!s.menuOn ? "on" : ""} onClick={() => update({ menuOn: false })}>
              {e.noMenu}
            </button>
          </div>

          {s.menuOn && (
            <>
              <label className="field">
                {e.menuTitle}
                <input className="inp" value={menuTitle(s)} onChange={(x) => update({ menuTitle: x.target.value })} />
              </label>

              <div className="field">
                {e.buttons}
                <label className="row" style={{ gap: 10 }}>
                  <input
                    type="checkbox"
                    checked={s.menuPlayAll}
                    disabled={onlyPlayAll}
                    onChange={(x) => update({ menuPlayAll: x.target.checked })}
                  />
                  {e.playAll}
                </label>
                <label className="row" style={{ gap: 10 }}>
                  <input
                    type="checkbox"
                    checked={s.menuPerVideo}
                    disabled={onlyPerVideo}
                    onChange={(x) => update({ menuPerVideo: x.target.checked })}
                  />
                  {e.perVideo}
                </label>
                {s.menuPerVideo && (
                  <div className="labels">
                    {videos.map((v, i) => (
                      <div className="lab-row" key={v.id}>
                        <span className="sw" style={{ background: VIDEO_COLORS[i % VIDEO_COLORS.length] }} />
                        <input
                          className="inp"
                          value={videoLabel(v)}
                          aria-label={e.renameLabel(i + 1)}
                          title={v.name}
                          onChange={(x) => setVideoLabel(v.id, x.target.value)}
                        />
                      </div>
                    ))}
                    {!videos.length && <span className="muted">{e.noVideos}</span>}
                  </div>
                )}
              </div>

              <div className="field">
                {e.background}
                <div className="sws">
                  {PRESETS.map((p) => (
                    <button
                      key={p}
                      className={`swb ${!s.menuPicture && s.menuPreset === p ? "on" : ""}`}
                      style={{ background: PRESET_CSS[p] }}
                      title={e.presets[p]}
                      aria-label={e.presets[p]}
                      aria-pressed={!s.menuPicture && s.menuPreset === p}
                      onClick={() => update({ menuPreset: p, menuPicture: null })}
                    />
                  ))}
                  <button className={`btn sm pic ${s.menuPicture ? "on" : ""}`} onClick={() => void pickMenuPicture()} disabled={!app}>
                    {e.picture}
                  </button>
                </div>
                {s.menuPicture && (
                  <div className="row pic-row">
                    <span className="muted breakable" style={{ flex: 1 }} title={s.menuPicture}>
                      {fileName(s.menuPicture)}
                    </span>
                    <button className="btn sm" onClick={() => update({ menuPicture: null })} aria-label={e.removePicture}>
                      ✕
                    </button>
                  </div>
                )}
              </div>

              <div className="field">
                {e.highlight}
                <div className="sws">
                  {HIGHLIGHTS.map((c) => (
                    <button
                      key={c}
                      className={`swb hl ${s.menuHighlight === c ? "on" : ""}`}
                      style={{ background: c }}
                      title={e.highlightNames[c]}
                      aria-label={e.highlightNames[c]}
                      aria-pressed={s.menuHighlight === c}
                      onClick={() => update({ menuHighlight: c })}
                    />
                  ))}
                  <span className="muted hl-hint">{e.highlightHint}</span>
                </div>
              </div>

              {s.menuPerVideo && (
                <div className="field">
                  {e.after}
                  <div className="seg full">
                    <button className={s.menuAfter === "menu" ? "on" : ""} onClick={() => update({ menuAfter: "menu" })}>
                      {e.afterMenu}
                    </button>
                    <button className={s.menuAfter === "next" ? "on" : ""} onClick={() => update({ menuAfter: "next" })}>
                      {e.afterNext}
                    </button>
                  </div>
                </div>
              )}
            </>
          )}

          <button className="btn acc next" onClick={() => onGo("burn")}>
            {e.next}
          </button>
        </section>
      </div>
    </>
  );
}
