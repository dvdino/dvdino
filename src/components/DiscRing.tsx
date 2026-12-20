import { t } from "../i18n/uk";
import { fmtGb } from "../lib/store";

const CIRC = 2 * Math.PI * 21; // r = 21

export function DiscRing({ usedBytes, capacityBytes, discType }: { usedBytes: number; capacityBytes: number; discType: "DVD-5" | "DVD-9" }) {
  const fit = usedBytes <= capacityBytes;
  const pct = capacityBytes > 0 ? Math.min(1, usedBytes / capacityBytes) : 0;
  const label = `${fmtGb(usedBytes)} / ${fmtGb(capacityBytes)} ${t.disc.gb}`;
  return (
    <div className="disc" role="img" aria-label={`${discType}: ${label}`}>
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
          {label}
        </div>
      </div>
    </div>
  );
}
