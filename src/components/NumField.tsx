// Числове поле в стилі програми: свої кнопки «більше / менше» замість системних стрілочок.
// Затиснута кнопка повторює крок, як системна.
import { useEffect, useRef, type CSSProperties } from "react";

export function NumField({
  value,
  min,
  max,
  step = 1,
  onChange,
  label,
  style,
  className = "",
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number, first: boolean) => void;
  label?: string;
  style?: CSSProperties;
  className?: string;
}) {
  const timer = useRef<number | null>(null);
  const live = useRef(value);
  live.current = value;
  const stop = () => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
  };
  useEffect(() => stop, []);
  const clamp = (v: number) => Math.min(max, Math.max(min, Math.round(v / step) * step));
  const bump = (dir: 1 | -1, first: boolean) => {
    const n = clamp(live.current + dir * step);
    if (n !== live.current) onChange(n, first);
    live.current = n;
  };
  const hold = (dir: 1 | -1) => {
    bump(dir, true);
    const again = (wait: number) => {
      timer.current = window.setTimeout(() => {
        bump(dir, false);
        again(60);
      }, wait);
    };
    again(400);
  };
  const arrow = (dir: 1 | -1) => (
    <button
      type="button"
      tabIndex={-1}
      aria-hidden="true"
      className="num-step"
      disabled={dir > 0 ? value >= max : value <= min}
      onPointerDown={(ev) => {
        ev.preventDefault();
        hold(dir);
      }}
      onPointerUp={stop}
      onPointerLeave={stop}
      onPointerCancel={stop}
    >
      <svg width="10" height="10" viewBox="0 0 10 10">
        <path d={dir > 0 ? "M2.5 6.2 5 3.7 7.5 6.2" : "M2.5 3.8 5 6.3 7.5 3.8"} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </button>
  );
  return (
    <span className={`num ${className}`} style={style}>
      <input
        className="inp mono"
        type="number"
        inputMode="decimal"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={label}
        onChange={(x) => {
          const v = Number(x.target.value);
          if (x.target.value !== "" && Number.isFinite(v)) onChange(clamp(v), true);
        }}
      />
      <span className="num-steps">
        {arrow(1)}
        {arrow(-1)}
      </span>
    </span>
  );
}
