import { t } from "../i18n/uk";

// Корисна ємність дисків (бриф): DVD-5 — 4,38 ГБ, DVD-9 — 7,95 ГБ.
export const DISC_CAPACITY_GB = { "DVD-5": 4.38, "DVD-9": 7.95 } as const;

const CIRC = 2 * Math.PI * 21; // r = 21

const fmt = (n: number) => n.toFixed(2).replace(".", ",");

export function DiscRing({ usedGb, discType }: { usedGb: number; discType: "DVD-5" | "DVD-9" }) {
  const cap = DISC_CAPACITY_GB[discType];
  const fit = usedGb <= cap;
  const pct = Math.min(1, usedGb / cap);
  return (
    <div className="disc" role="img" aria-label={`${discType}: ${fmt(usedGb)} / ${fmt(cap)} ${t.disc.gb}`}>
      <svg width="52" height="52" viewBox="0 0 52 52" aria-hidden="true">
        <circle cx="26" cy="26" r="21" fill="none" stroke="#26262B" strokeWidth="5" />
        {pct > 0 && (
          <circle
            cx="26"
            cy="26"
            r="21"
            fill="none"
            stroke={fit ? "var(--acc)" : "var(--err)"}
            strokeWidth="5"
            strokeLinecap="round"
            strokeDasharray={`${pct * CIRC} ${CIRC}`}
            transform="rotate(-90 26 26)"
          />
        )}
      </svg>
      <div>
        <div className="t">{discType}</div>
        <div className="mono muted" style={{ fontSize: 12 }}>
          {fmt(usedGb)} / {fmt(cap)} {t.disc.gb}
        </div>
      </div>
    </div>
  );
}
