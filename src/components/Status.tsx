// Значок стану в рядках перевірок: лаймовий квадрат із галочкою (як прапорці),
// помаранчевий квадрат зі знаком оклику для попередження, сірий «i» для підказки.
export type StatusKind = "ok" | "warn" | "info";

export function Status({ kind }: { kind: StatusKind }) {
  return (
    <b className={`st ${kind}`} aria-hidden="true">
      {kind === "ok" ? (
        <svg width="14" height="14" viewBox="0 0 14 14">
          <path d="M2.5 7.4l2.9 2.9 6.1-6.6" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      ) : kind === "warn" ? (
        <svg width="14" height="14" viewBox="0 0 14 14">
          <path d="M7 2.6v5.4" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
          <circle cx="7" cy="11" r="1.3" fill="currentColor" />
        </svg>
      ) : (
        <svg width="14" height="14" viewBox="0 0 14 14">
          <circle cx="7" cy="3.4" r="1.3" fill="currentColor" />
          <path d="M7 6.4v5" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
        </svg>
      )}
    </b>
  );
}
