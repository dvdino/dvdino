// Готові фони й анімації меню (етап 5) для перегляду в редакторі. Та сама математика, що
// в src-tauri/menu/src/render.rs (draw_preset, draw_behind, draw_front, compose_frame):
// частинки стоять на тих самих місцях, бо генератор випадкових чисел однаковий.
import type { MenuPreset } from "./api";

export type Anim = "none" | "zoom" | "light" | "dust" | "snow" | "confetti" | "grain" | "lines";
export const ANIMS: Anim[] = ["none", "zoom", "light", "dust", "snow", "confetti", "grain", "lines"];

const W = 720;
const H = 540;
const TAU = Math.PI * 2;

/** mulberry32, як Rng у Rust. */
export class Rng {
  private a: number;
  constructor(seed: number) {
    this.a = seed >>> 0;
  }
  unit(): number {
    this.a = (this.a + 0x6d2b79f5) >>> 0;
    let t = this.a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
}

const LIGHT_PRESETS: MenuPreset[] = ["sand", "paper", "rose", "sky"];
export const isLightPreset = (p: MenuPreset) => LIGHT_PRESETS.includes(p);

const rgba = (hex: string, a: number) => {
  const h = hex.replace("#", "");
  const n = parseInt(h.length === 3 ? h.split("").map((c) => c + c).join("") : h.slice(0, 6), 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
};

function glowAt(g: CanvasRenderingContext2D, cx: number, cy: number, r: number, c: string, a: number) {
  const rg = g.createRadialGradient(cx, cy, 0, cx, cy, Math.max(1, r));
  rg.addColorStop(0, rgba(c, a));
  rg.addColorStop(1, rgba(c, 0));
  g.fillStyle = rg;
  g.fillRect(0, 0, W, H);
}

function fillLinear(g: CanvasRenderingContext2D, diag: boolean, stops: [number, string][]) {
  const lg = diag ? g.createLinearGradient(0, 0, W, H) : g.createLinearGradient(0, 0, 0, H);
  for (const [p, c] of stops) lg.addColorStop(p, c);
  g.fillStyle = lg;
  g.fillRect(0, 0, W, H);
}

const OLD: Partial<Record<MenuPreset, [string, string, string, number, number, number]>> = {
  night: ["#0B0C0E", "#101614", "#AEFF00", 0.86, 0.92, 0.22],
  graphite: ["#2E2E35", "#141416", "#FFFFFF", 0.15, 0.1, 0.07],
  ocean: ["#0B3A5E", "#06121F", "#3DD9FF", 0.85, 0.9, 0.16],
  forest: ["#0F3B2B", "#07140F", "#2EE6A6", 0.85, 0.9, 0.14],
  plum: ["#3B1442", "#120616", "#FF6BD5", 0.85, 0.9, 0.13],
};

function dots(g: CanvasRenderingContext2D, seed: number, n: number, color: string, r0: number, r1: number, a0: number, a1: number) {
  const rng = new Rng(seed);
  for (let i = 0; i < n; i++) {
    const x = rng.unit() * W;
    const y = rng.unit() * H;
    const r = r0 + rng.unit() * r1;
    const a = a1 ? a0 + rng.unit() * a1 : a0;
    g.fillStyle = rgba(color, a);
    g.beginPath();
    g.arc(x, y, r, 0, TAU);
    g.fill();
  }
}

/** Готовий фон на весь кадр 720×540. */
export function drawPreset(g: CanvasRenderingContext2D, preset: MenuPreset) {
  const old = OLD[preset];
  if (old) {
    const [a, b, glow, gx, gy, ga] = old;
    fillLinear(g, preset === "night", [
      [0, a],
      [1, b],
    ]);
    const rg = g.createRadialGradient(gx * W, gy * H, 0, gx * W, gy * H, 558);
    rg.addColorStop(0, rgba(glow, ga));
    rg.addColorStop(0.55, rgba(glow, ga * 0.28));
    rg.addColorStop(1, rgba(glow, 0));
    g.fillStyle = rg;
    g.fillRect(0, 0, W, H);
    if (preset === "night") {
      g.lineWidth = 2;
      g.strokeStyle = "rgba(174,255,0,.07)";
      for (const r of [150, 60]) {
        g.beginPath();
        g.arc(610, 300, r, 0, TAU);
        g.stroke();
      }
      g.lineWidth = 30;
      g.strokeStyle = "rgba(255,255,255,.04)";
      g.beginPath();
      g.arc(610, 300, 105, 0, TAU);
      g.stroke();
    }
    return;
  }
  switch (preset) {
    case "sunset":
      fillLinear(g, false, [[0, "#FF9A5A"], [1, "#5B2A6E"]]);
      glowAt(g, 0.3 * W, 0.6 * H, 0.5 * W, "#FFD27A", 0.5);
      break;
    case "aurora":
      fillLinear(g, false, [[0, "#06121A"], [1, "#0A0A14"]]);
      glowAt(g, 0.3 * W, 0.3 * H, 0.6 * W, "#2EE6A6", 0.35);
      glowAt(g, 0.75 * W, 0.45 * H, 0.6 * W, "#8C6BFF", 0.3);
      break;
    case "midnight": {
      fillLinear(g, false, [[0, "#0E1F45"], [1, "#061024"]]);
      glowAt(g, 560, 90, 300, "#7FB8FF", 0.18);
      dots(g, 2, 70, "#FFFFFF", 0.7, 1.3, 0.35, 0.45);
      break;
    }
    case "ember":
      fillLinear(g, false, [[0, "#2A0A06"], [1, "#0C0302"]]);
      glowAt(g, 0.5 * W, H, 0.8 * W, "#FF5A1F", 0.45);
      break;
    case "dots":
      g.fillStyle = "#141416";
      g.fillRect(0, 0, W, H);
      g.fillStyle = "#3A3A42";
      for (let y = 9; y < H; y += 18)
        for (let x = 9; x < W; x += 18) {
          g.beginPath();
          g.arc(x, y, 1.6, 0, TAU);
          g.fill();
        }
      break;
    case "stripes":
      g.fillStyle = "#1B1B20";
      g.fillRect(0, 0, W, H);
      g.strokeStyle = "#26262D";
      g.lineWidth = 9;
      g.beginPath();
      for (let x = -H; x < W; x += 22) {
        g.moveTo(x, H);
        g.lineTo(x + H, 0);
      }
      g.stroke();
      break;
    case "sand":
      fillLinear(g, false, [[0, "#F1E3C8"], [1, "#D9BF94"]]);
      break;
    case "paper":
      g.fillStyle = "#F1E8D8";
      g.fillRect(0, 0, W, H);
      dots(g, 9, 300, "#C9B89A", 0.8, 1.6, 0.25, 0);
      break;
    case "rose":
      fillLinear(g, true, [[0, "#FFD9E2"], [1, "#F59BB4"]]);
      break;
    case "sky":
      fillLinear(g, false, [[0, "#CFE9FF"], [1, "#7FB8F0"]]);
      break;
    case "cinema":
      g.fillStyle = "#0B0A10";
      g.fillRect(0, 0, W, H);
      glowAt(g, 360, 250, 380, "#E9C47A", 0.16);
      glowAt(g, 120, 460, 260, "#6B3BFF", 0.12);
      g.fillStyle = "#000";
      g.fillRect(0, 0, W, 60);
      g.fillRect(0, 480, W, 60);
      break;
    case "tape":
      g.fillStyle = "#0B0E2A";
      g.fillRect(0, 0, W, H);
      glowAt(g, 360, 270, 420, "#2B3BFF", 0.25);
      g.fillStyle = "rgba(0,0,0,.16)";
      for (let y = 0; y < H; y += 4) g.fillRect(0, y, W, 1.2);
      break;
    case "party":
      fillLinear(g, true, [[0, "#FF4F8B"], [0.55, "#FF8A3D"], [1, "#FFC93D"]]);
      break;
  }
}

/** CSS для кружечка фону в списку (маленьке наближення). */
export const PRESET_CSS: Record<MenuPreset, string> = {
  night: "radial-gradient(circle at 86% 92%, rgba(174,255,0,.32), transparent 75%), linear-gradient(135deg, #0B0C0E, #101614)",
  graphite: "radial-gradient(circle at 15% 10%, rgba(255,255,255,.08), transparent 70%), linear-gradient(#2E2E35, #141416)",
  ocean: "radial-gradient(circle at 85% 90%, rgba(61,217,255,.28), transparent 75%), linear-gradient(#0B3A5E, #06121F)",
  forest: "radial-gradient(circle at 85% 90%, rgba(46,230,166,.24), transparent 75%), linear-gradient(#0F3B2B, #07140F)",
  plum: "radial-gradient(circle at 85% 90%, rgba(255,107,213,.22), transparent 75%), linear-gradient(#3B1442, #120616)",
  sunset: "radial-gradient(circle at 30% 60%, rgba(255,210,122,.5), transparent 60%), linear-gradient(#FF9A5A, #5B2A6E)",
  aurora: "radial-gradient(circle at 30% 30%, rgba(46,230,166,.35), transparent 60%), radial-gradient(circle at 75% 45%, rgba(140,107,255,.3), transparent 60%), linear-gradient(#06121A, #0A0A14)",
  midnight: "radial-gradient(1px 1px at 30% 40%, #fff, transparent), radial-gradient(1px 1px at 70% 25%, #fff, transparent), radial-gradient(1px 1px at 55% 70%, #fff, transparent), linear-gradient(#0E1F45, #061024)",
  ember: "radial-gradient(circle at 50% 100%, rgba(255,90,31,.45), transparent 75%), linear-gradient(#2A0A06, #0C0302)",
  dots: "radial-gradient(circle, #3A3A42 1.2px, transparent 1.5px) 0 0 / 7px 7px, #141416",
  stripes: "repeating-linear-gradient(-45deg, #26262D 0 3px, #1B1B20 3px 8px)",
  sand: "linear-gradient(#F1E3C8, #D9BF94)",
  paper: "radial-gradient(circle, #C9B89A 0.6px, transparent 1px) 0 0 / 6px 6px, #F1E8D8",
  rose: "linear-gradient(135deg, #FFD9E2, #F59BB4)",
  sky: "linear-gradient(#CFE9FF, #7FB8F0)",
  cinema: "linear-gradient(#000 0 18%, transparent 18% 82%, #000 82%), radial-gradient(circle at 50% 45%, rgba(233,196,122,.25), transparent 70%), #0B0A10",
  tape: "repeating-linear-gradient(#0000 0 3px, rgba(0,0,0,.2) 3px 4px), radial-gradient(circle, rgba(43,59,255,.35), transparent 75%), #0B0E2A",
  party: "linear-gradient(135deg, #FF4F8B, #FF8A3D 55%, #FFC93D)",
};

export type Motion = { anim: Anim; highlight: string; light: boolean; secs: number };

const laps = (v: number, secs: number, span: number) => Math.max(1, Math.round((v * secs) / span));
const wrap = (v: number, m: number) => ((v % m) + m) % m;

export function zoomScale(m: Motion, tt: number) {
  return m.anim === "zoom" ? 1 + 0.06 * (0.5 - 0.5 * Math.cos(TAU * tt)) : 1;
}

/** Анімація за написами. */
export function drawBehind(g: CanvasRenderingContext2D, m: Motion, tt: number) {
  switch (m.anim) {
    case "light": {
      const cols = [m.highlight, m.light ? "#FFB36B" : "#3B6CFF"];
      cols.forEach((c, k) => {
        const ang = TAU * (tt + k * 0.5);
        const cx = 470 - 120 * k + 140 * Math.cos(ang);
        const cy = 300 + 90 * Math.sin(ang * (k === 0 ? -1 : 1));
        glowAt(g, cx, cy, 260, c, m.light ? 0.3 : 0.35);
      });
      break;
    }
    case "dust": {
      const c = m.light ? "#C08A3E" : "#FFFFFF";
      const a = m.light ? 0.75 : 0.6;
      const rng = new Rng(3);
      for (let i = 0; i < 50; i++) {
        const x0 = rng.unit() * W, y0 = rng.unit() * H, r = 0.8 + rng.unit() * 2.2, v = 12 + rng.unit() * 24, ph = rng.unit(), tw0 = rng.unit();
        const y = wrap(y0 - tt * H * laps(v, m.secs, H), H);
        const x = x0 + 10 * Math.sin(TAU * (2 * tt + ph));
        const tw = 0.5 + 0.5 * Math.sin(TAU * (3 * tt + tw0));
        g.fillStyle = rgba(c, a * (0.3 + 0.7 * tw));
        g.beginPath();
        g.arc(x, y, r, 0, TAU);
        g.fill();
      }
      break;
    }
    case "snow": {
      const c = m.light ? "#9FB7D1" : "#FFFFFF";
      const rng = new Rng(5);
      const span = H + 20;
      g.fillStyle = rgba(c, 0.85);
      for (let i = 0; i < 80; i++) {
        const x0 = rng.unit() * W, y0 = rng.unit() * span, sz = 2 + rng.unit() * 4, v = 30 + rng.unit() * 40, ph = rng.unit();
        const y = wrap(y0 + tt * span * laps(v, m.secs, span), span) - 10;
        const x = x0 + 14 * Math.sin(TAU * (2 * tt + ph));
        g.beginPath();
        g.arc(x, y, sz * 0.6, 0, TAU);
        g.fill();
      }
      break;
    }
    case "confetti": {
      const cols = ["#FFFFFF", "#4B2BFF", "#1FD1B2", "#FFF15C", "#FF4F8B"];
      const rng = new Rng(7);
      const span = H + 20;
      for (let i = 0; i < 56; i++) {
        const x0 = rng.unit() * W, y0 = rng.unit() * span, sz = 2.5 + rng.unit() * 3.5, v = 40 + rng.unit() * 40, ph = rng.unit(), ci = rng.unit(),
          turns = 1 + Math.floor(rng.unit() * 3), a0 = rng.unit();
        const y = wrap(y0 + tt * span * laps(v, m.secs, span), span) - 10;
        const x = x0 + 14 * Math.sin(TAU * (2 * tt + ph));
        const ang = TAU * (turns * tt + a0);
        g.save();
        g.translate(x, y);
        g.rotate(ang);
        g.fillStyle = cols[Math.min(4, Math.floor(ci * 5))];
        g.fillRect(-sz, -sz * 0.4, sz * 2, sz * 0.8);
        g.restore();
      }
      break;
    }
    case "lines": {
      const n = 7;
      g.lineWidth = 1.6;
      for (let k = 0; k < n; k++) {
        const ph = TAU * (tt + k / n);
        const base = 330 + k * 22;
        g.beginPath();
        g.moveTo(-20, base);
        for (let xs = -20; xs <= 760; xs += 20) g.lineTo(xs, base + 28 * Math.sin(xs / 120 + ph) + 10 * Math.sin(xs / 47 - ph * 2));
        g.strokeStyle = rgba(m.highlight, 0.4 * (1 - (k / n) * 0.6));
        g.stroke();
      }
      break;
    }
  }
}

/** Плівкове зерно поверх написів. */
export function drawFront(g: CanvasRenderingContext2D, m: Motion, idx: number) {
  if (m.anim !== "grain") return;
  const rng = new Rng((Math.imul(idx >>> 0, 2654435761) + 11) >>> 0);
  for (let i = 0; i < 260; i++) {
    const x = Math.floor(rng.unit() * (W - 2)), y = Math.floor(rng.unit() * (H - 2)), white = rng.unit() < 0.5, a = 0.25 + rng.unit() * 0.4;
    g.fillStyle = white ? `rgba(255,255,255,${a})` : `rgba(0,0,0,${a})`;
    g.fillRect(x, y, 2, 2);
  }
  g.fillStyle = `rgba(255,255,255,${0.025 + 0.02 * Math.sin(idx * 1.7)})`;
  g.fillRect(0, 0, W, H);
}

/** Один кадр рухомого меню: фон з наближенням, затемнення, анімація, написи, зерно. */
export function composeFrame(g: CanvasRenderingContext2D, base: CanvasImageSource | null, overlay: CanvasImageSource | null, dim: number, m: Motion, tt: number, idx: number) {
  g.save();
  g.fillStyle = "#000";
  g.fillRect(0, 0, W, H);
  const z = zoomScale(m, tt);
  if (base) {
    g.translate(W / 2, H / 2);
    g.scale(z, z);
    g.translate(-W / 2, -H / 2);
    g.drawImage(base, 0, 0, W, H);
  }
  g.restore();
  if (dim > 0) {
    g.fillStyle = `rgba(0,0,0,${Math.min(80, dim) / 100})`;
    g.fillRect(0, 0, W, H);
  }
  drawBehind(g, m, tt);
  if (overlay) g.drawImage(overlay, 0, 0, W, H);
  drawFront(g, m, idx);
}
