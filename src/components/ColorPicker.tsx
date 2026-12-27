// Свій вибір кольору в стилі програми (замість системного вікна): квадрат насиченості й
// яскравості, смуга відтінку і поле для коду кольору. `phase` каже, де ми в русі мишею:
// "start" — початок (можна запам'ятати для Undo), "move" — під час руху, "end" — кінець.
import { useEffect, useRef, useState, type PointerEvent } from "react";
import { t } from "../i18n";

export type ColorPhase = "start" | "move" | "end";

const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));

function hexToHsv(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  const n = m ? parseInt(m[1], 16) : 0xffffff;
  const r = ((n >> 16) & 255) / 255;
  const g = ((n >> 8) & 255) / 255;
  const b = (n & 255) / 255;
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d) h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [((h * 60 + 360) % 360) / 360, max ? d / max : 0, max];
}

function hsvToHex(h: number, s: number, v: number): string {
  const f = (k: number) => {
    const x = (k + h * 6) % 6;
    return v - v * s * Math.max(0, Math.min(x, 4 - x, 1));
  };
  return "#" + [f(5), f(3), f(1)].map((c) => Math.round(c * 255).toString(16).padStart(2, "0")).join("").toUpperCase();
}

export function ColorPicker({ value, onChange, on, label }: { value: string; onChange: (c: string, phase: ColorPhase) => void; on: boolean; label?: string }) {
  const [open, setOpen] = useState(false);
  const [hsv, setHsv] = useState(() => hexToHsv(value));
  const [hex, setHex] = useState(value.toUpperCase());
  const box = useRef<HTMLSpanElement>(null);

  // Колір змінився ззовні (Undo, інший елемент) — оновлюємо повзунки.
  useEffect(() => {
    if (hsvToHex(...hsv) !== value.toUpperCase()) setHsv(hexToHsv(value));
    setHex(value.toUpperCase());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value]);

  useEffect(() => {
    if (!open) return;
    const off = (ev: MouseEvent) => !box.current?.contains(ev.target as Node) && setOpen(false);
    const esc = (ev: globalThis.KeyboardEvent) => ev.key === "Escape" && setOpen(false);
    document.addEventListener("pointerdown", off);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", off);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const set = (n: [number, number, number], phase: ColorPhase) => {
    setHsv(n);
    onChange(hsvToHex(...n), phase);
  };

  // Перетягування в квадраті чи на смузі відтінку.
  const drag = (kind: "sv" | "hue") => (ev: PointerEvent<HTMLDivElement>) => {
    const el = ev.currentTarget;
    el.setPointerCapture(ev.pointerId);
    let cur = hsv;
    const at = (e: { clientX: number; clientY: number }, phase: ColorPhase) => {
      const r = el.getBoundingClientRect();
      const x = clamp((e.clientX - r.left) / r.width);
      const y = clamp((e.clientY - r.top) / r.height);
      cur = kind === "sv" ? [cur[0], x, 1 - y] : [x, cur[1], cur[2]];
      set(cur, phase);
    };
    at(ev, "start");
    const move = (e: globalThis.PointerEvent) => at(e, "move");
    const up = (e: globalThis.PointerEvent) => {
      at(e, "end");
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  const hueHex = hsvToHex(hsv[0], 1, 1);
  const name = label ?? t.pages.editor.ownColor;
  return (
    <span className="cp" ref={box}>
      <button
        type="button"
        className={`swb sm own ${on ? "on" : ""}`}
        style={on ? { background: value } : undefined}
        title={name}
        aria-label={name}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      />
      {open && (
        <span className="cp-pop" role="dialog" aria-label={t.pages.editor.pickColor}>
          <div
            className="cp-sv"
            style={{ background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, ${hueHex})` }}
            onPointerDown={drag("sv")}
          >
            <i style={{ left: `${hsv[1] * 100}%`, top: `${(1 - hsv[2]) * 100}%`, background: hsvToHex(...hsv) }} />
          </div>
          <div className="cp-hue" onPointerDown={drag("hue")}>
            <i style={{ left: `${hsv[0] * 100}%`, background: hueHex }} />
          </div>
          <label className="cp-hex">
            <span className="muted">{t.pages.editor.hex}</span>
            <input
              className="inp mono"
              value={hex}
              maxLength={7}
              onChange={(x) => {
                const v = x.target.value.toUpperCase();
                setHex(v);
                const full = v.startsWith("#") ? v : `#${v}`;
                if (/^#[0-9A-F]{6}$/.test(full)) {
                  setHsv(hexToHsv(full));
                  onChange(full, "start");
                }
              }}
              onKeyDown={(x) => x.key === "Enter" && setOpen(false)}
            />
            <i className="cp-now" style={{ background: hsvToHex(...hsv) }} />
          </label>
        </span>
      )}
    </span>
  );
}
