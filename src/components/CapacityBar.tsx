import { t } from "../i18n";
import { fmtGb, VIDEO_COLORS } from "../lib/store";

// Смуга «Що буде на диску»: одна фігура, заокруглена лише на кінцях доріжки,
// відрізки відео стикуються рівними краями.
export function CapacityBar({
  names,
  sizes,
  usedBytes,
  capacityBytes,
  thin,
}: {
  names: string[];
  sizes: number[];
  usedBytes: number;
  capacityBytes: number;
  thin?: boolean;
}) {
  const cap = capacityBytes || 1;
  return (
    <div className={`stack ${thin ? "thin" : ""}`} role="img" aria-label={`${fmtGb(usedBytes)} ${t.pages.burn.of} ${fmtGb(capacityBytes)} ${t.disc.gb}`}>
      {names.map((n, i) => (
        <div
          key={i}
          title={n}
          style={{ width: `${Math.min(100, ((sizes[i] ?? 0) / cap) * 100)}%`, background: VIDEO_COLORS[i % VIDEO_COLORS.length] }}
        />
      ))}
    </div>
  );
}
