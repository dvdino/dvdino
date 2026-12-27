// Випадне меню в стилі програми (замість системного списку): кнопка з назвою вибраного
// і список під нею. Працює з клавіатури: ↑ ↓ — по пунктах, Enter — вибрати, Esc — закрити.
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";

export type SelectOption = { value: string; label: string; disabled?: boolean };
export type SelectGroup = { label?: string; options: SelectOption[] };

export function Select({
  value,
  groups,
  onChange,
  disabled,
  label,
  className = "",
}: {
  value: string;
  groups: SelectGroup[];
  onChange: (v: string) => void;
  disabled?: boolean;
  label?: string;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();
  const all = groups.flatMap((g) => g.options);
  const usable = all.filter((o) => !o.disabled);
  const cur = all.find((o) => o.value === value);
  const [hot, setHot] = useState(value);

  useEffect(() => {
    if (!open) return;
    setHot(value);
    const off = (ev: PointerEvent) => !box.current?.contains(ev.target as Node) && setOpen(false);
    document.addEventListener("pointerdown", off);
    return () => document.removeEventListener("pointerdown", off);
  }, [open, value]);

  // Вибраний пункт видно у списку, навіть якщо він довгий (наприклад, шрифти комп'ютера).
  useEffect(() => {
    if (!open || !list.current) return;
    const el = [...list.current.querySelectorAll<HTMLElement>("[data-v]")].find((x) => x.dataset.v === hot);
    el?.scrollIntoView?.({ block: "nearest" });
  }, [open, hot]);

  const pick = (v: string) => {
    setOpen(false);
    if (v !== value) onChange(v);
  };
  const onKey = (ev: KeyboardEvent) => {
    if (ev.key === "Escape" && open) {
      ev.preventDefault();
      ev.stopPropagation();
      setOpen(false);
    } else if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      ev.preventDefault();
      if (!open) return setOpen(true);
      const i = usable.findIndex((o) => o.value === hot);
      const n = usable[Math.max(0, Math.min(usable.length - 1, i + (ev.key === "ArrowDown" ? 1 : -1)))];
      if (n) setHot(n.value);
    } else if (ev.key === "Enter" || ev.key === " ") {
      ev.preventDefault();
      if (open) pick(hot);
      else setOpen(true);
    }
  };

  return (
    <div className={`sel ${open ? "open" : ""} ${className}`} ref={box}>
      <button
        type="button"
        className="inp sel-btn"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={id}
        aria-label={label}
        disabled={disabled}
        onClick={() => setOpen(!open)}
        onKeyDown={onKey}
      >
        <span className="sel-val">{cur?.label ?? value}</span>
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path d="M3 4.5 6 7.5 9 4.5" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </button>
      {open && (
        <div className="sel-pop" role="listbox" id={id} ref={list}>
          {groups.map((g, gi) => (
            <div key={gi} role="group" aria-label={g.label}>
              {g.label && <div className="sel-head">{g.label}</div>}
              {g.options.map((o) => (
                <div
                  key={o.value}
                  data-v={o.value}
                  role="option"
                  aria-selected={o.value === value}
                  aria-disabled={o.disabled}
                  className={`sel-opt ${o.value === value ? "on" : ""} ${o.value === hot ? "hot" : ""} ${o.disabled ? "off" : ""}`}
                  onPointerEnter={() => !o.disabled && setHot(o.value)}
                  onClick={() => !o.disabled && pick(o.value)}
                >
                  {o.label}
                </div>
              ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
