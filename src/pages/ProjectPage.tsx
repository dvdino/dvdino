import { t } from "../i18n";
import { inApp } from "../lib/api";
import { pickVideos, removeVideo, setChapters } from "../lib/actions";
import { chapterEvery, fmtDur, fmtGb, fmtNum, readyVideos, update, useStore } from "../lib/store";
import type { View } from "../components/Sidebar";
import { Status } from "../components/Status";
import { CapacityBar } from "../components/CapacityBar";
import { NumField } from "../components/NumField";
import { XIcon } from "../components/XIcon";

const p = t.pages.project;

export function ProjectPage({ onGo, dragOver }: { onGo: (v: View) => void; dragOver: boolean }) {
  const s = useStore((x) => x);
  const app = inApp();
  const ready = readyVideos(s);
  const plan = s.plan;

  return (
    <>
      <div className="head">
        <h1>
          {p.title} <b>{p.titleB}</b>
        </h1>
      </div>
      <div className="grid project">
        <section className="card">
          <h2>{p.videos}</h2>
          <button
            type="button"
            className={`drop ${dragOver ? "over" : ""}`}
            onClick={() => app && void pickVideos()}
            disabled={!app}
          >
            <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
              <path d="M12 16V4M6 10l6-6 6 6M4 20h16" />
            </svg>
            <span>{p.dropText}</span>
            <span className="btn sm acc">{p.pick}</span>
            <span className="muted">{app ? p.formats : p.browserOnly}</span>
          </button>
          <div className="vids">
            {s.videos.map((v) => (
              <div className={`vid ${v.error ? "bad" : ""}`} key={v.id}>
                <div className="th">
                  {v.thumb && <img src={v.thumb} alt="" />}
                  {!v.loading && !v.error && <span>{fmtDur(v.duration)}</span>}
                </div>
                <div className="vid-body">
                  <div className="vid-name" title={v.path}>
                    {v.name}
                  </div>
                  {v.loading ? (
                    <div className="muted">{p.reading}</div>
                  ) : v.error ? (
                    <div className="muted err-text">{v.error}</div>
                  ) : (
                    <div className="muted row" style={{ gap: 6 }}>
                      {p.chapters}
                      <NumField
                        className="sm"
                        style={{ width: 72 }}
                        min={1}
                        max={99}
                        value={v.chapters}
                        label={p.chaptersLabel}
                        onChange={(n) => setChapters(v.id, n)}
                      />
                      · {p.every(chapterEvery(v))}
                    </div>
                  )}
                </div>
                <button className="btn sm icon" onClick={() => removeVideo(v.id)} aria-label={p.remove(v.name)} disabled={v.loading}>
                  <XIcon />
                </button>
              </div>
            ))}
            {!s.videos.length && <div className="muted">{p.empty}</div>}
          </div>
        </section>

        <section className="card settings">
          <h2>{p.disc}</h2>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>{p.discType}</span>
            <div className="seg">
              {(["DVD-5", "DVD-9"] as const).map((d) => (
                <button key={d} className={s.disc === d ? "on" : ""} onClick={() => update({ disc: d })}>
                  {d}
                </button>
              ))}
            </div>
          </div>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>{p.standard}</span>
            <div className="seg">
              {(["PAL", "NTSC"] as const).map((d) => (
                <button key={d} className={s.standard === d ? "on" : ""} onClick={() => update({ standard: d })}>
                  {d}
                </button>
              ))}
            </div>
          </div>
          <label style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            {p.name}
            <input className="inp" value={s.name} placeholder={t.untitled} onChange={(e) => update({ name: e.target.value })} />
          </label>
          {!ready.length || !plan ? (
            <div className="chk">
              <Status kind="info" />
              <span style={{ flex: 1 }}>{p.noVideos}</span>
            </div>
          ) : (
            <>
            <div className="cap">
              <div className="row" style={{ justifyContent: "space-between" }}>
                <span className="muted">{t.pages.burn.onDisc}</span>
                <span className="mono muted">
                  {fmtGb(plan.totalBytes)} {t.pages.burn.of} {fmtGb(plan.capacityBytes)} {t.disc.gb}
                </span>
              </div>
              <CapacityBar
                names={ready.map((v) => v.name)}
                sizes={plan.sizes}
                usedBytes={plan.totalBytes}
                capacityBytes={plan.capacityBytes}
                thin
              />
            </div>
            <div className="chk">
              <Status kind={plan.fits ? "ok" : "warn"} />
              <span style={{ flex: 1 }}>
                {plan.fits ? p.fits(fmtDur(plan.totalSeconds), fmtNum(plan.videoKbps / 1000)) : p.noFit(fmtGb(plan.totalBytes))}
              </span>
            </div>
            </>
          )}
          <button className="btn acc next" onClick={() => onGo("burn")}>
            {p.next}
          </button>
        </section>
      </div>
    </>
  );
}
