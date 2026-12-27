import { useEffect, useState, type ReactElement } from "react";
import { t } from "../i18n";
import { inApp, menuPreview, type Mode, type Step } from "../lib/api";
import { cancelBuild, chooseFolder, chooseIsoPath, refreshDrives, startBuild } from "../lib/actions";
import { fmtDur, fmtGb, fmtNum, menuSpec, readyVideos, update, useStore, VIDEO_COLORS } from "../lib/store";
import { problemText } from "./menuText";
import type { View } from "../components/Sidebar";
import { Status } from "../components/Status";
import { CapacityBar } from "../components/CapacityBar";

const b = t.pages.burn;
const FIRE = ["#5A0F0A", "#8E1A10", "#C92A18", "#FF4A2E", "#FF8A2E", "#FFE436"];

// Іконки із заливкою: вирізи зроблено маскою, тож вони виглядають однаково на будь-якому фоні.
const icon = (id: string, shape: ReactElement, cuts: ReactElement) => (
  <svg width="32" height="32" viewBox="0 0 24 24" aria-hidden="true">
    <mask id={id}>
      <g fill="#fff">{shape}</g>
      <g fill="none" stroke="#000" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
        {cuts}
      </g>
    </mask>
    <rect width="24" height="24" fill="currentColor" mask={`url(#${id})`} />
  </svg>
);

const ICONS: Record<Mode, ReactElement> = {
  disc: icon(
    "ic-disc",
    <circle cx="12" cy="12" r="10" />,
    <>
      <circle cx="12" cy="12" r="2.6" fill="#000" stroke="none" />
      <path d="M12 5.6a6.4 6.4 0 0 1 6.4 6.4" />
    </>,
  ),
  iso: icon(
    "ic-iso",
    <path d="M6.5 2h7.3L19.5 7.7V20a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z" />,
    <>
      <path d="M13.6 2.3v5.6h5.6" />
      <circle cx="12" cy="15" r="3.6" />
      <circle cx="12" cy="15" r=".9" fill="#000" stroke="none" />
    </>,
  ),
  folder: icon(
    "ic-folder",
    <path d="M2.5 6.5a2 2 0 0 1 2-2h4.7l2.1 2.2h8.2a2 2 0 0 1 2 2v9.3a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2z" />,
    <path d="M3 9.6h18" />,
  ),
};

const MODES: [Mode, string, string][] = [
  ["disc", b.modeDisc, b.modeDiscHint],
  ["iso", b.modeIso, b.modeIsoHint],
  ["folder", b.modeFolder, b.modeFolderHint],
];

function stepsFor(mode: Mode, verify: boolean, alsoIso: boolean, menu: boolean): Step[] {
  const head: Step[] = menu ? ["encode", "menu", "author"] : ["encode", "author"];
  if (mode === "folder") return head;
  if (mode === "iso") return [...head, "iso"];
  return [...head, ...(alsoIso ? (["iso"] as Step[]) : []), "burn", ...(verify ? (["verify"] as Step[]) : [])];
}

const mins = (s: number) => (s < 90 ? `${Math.max(1, Math.round(s))} s` : `${Math.round(s / 60)} min`);

export function BurnPage({ onGo }: { onGo: (v: View) => void }) {
  const s = useStore((x) => x);
  const app = inApp();
  const [showLog, setShowLog] = useState(false);
  const videos = readyVideos(s);
  const plan = s.plan;
  const running = s.build === "running";
  const isWin = navigator.userAgent.includes("Windows");

  useEffect(() => {
    if (s.mode === "disc" && s.drives === null) void refreshDrives();
  }, [s.mode, s.drives]);

  // Перевірки меню (ті самі, що в редакторі): скільки сторінок і чи щось не дасть записати диск.
  const spec = menuSpec(s);
  const specKey = JSON.stringify(spec);
  useEffect(() => {
    if (!spec || !app) return;
    let live = true;
    menuPreview(spec, "", null, false)
      .then((r) => {
        const bad = r.problems.find((p) => p.blocks);
        if (live) update({ menuStatus: { pages: r.pages.length, blocking: bad ? problemText(bad) : null } });
      })
      .catch((e) => live && update({ menuStatus: { pages: 0, blocking: String(e) } }));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [specKey, app]);

  const drive = s.drives?.find((d) => d.id === s.driveId) ?? null;
  const need = plan?.totalBytes ?? 0;
  const driveOk =
    !!drive && drive.media === "dvd" && drive.blank && drive.freeBytes >= need && (s.disc === "DVD-5" || drive.dualLayer);

  // Перевірки перед записом: [гаразд?, текст, кнопка, куди веде]
  const checks: [boolean, string, string, View | "refresh" | null][] = [
    [videos.length > 0, videos.length ? b.chkVideos : b.chkNoVideos, videos.length ? "" : b.add, "project"],
    [!!plan?.fits, plan?.fits || !videos.length ? b.chkFits(s.disc) : b.chkNoFit(s.disc), plan?.fits ? "" : b.change, "project"],
  ];
  if (s.menuOn && s.menuStatus) {
    const ok = !s.menuStatus.blocking;
    checks.push([ok, ok ? b.chkMenu(s.menuStatus.pages) : s.menuStatus.blocking!, ok ? "" : b.change, "editor"]);
  }
  if (s.mode === "disc") {
    let text: string = b.chkDisc;
    if (!drive || drive.media === "none") text = b.chkNoDisc;
    else if (drive.media === "unsupported") text = b.unsupported(drive.kind ?? "");
    else if (!drive.blank) text = b.notBlank;
    else if (s.disc === "DVD-9" && !drive.dualLayer) text = b.dlRequired;
    else if (drive.freeBytes < need) text = b.chkSmallDisc;
    checks.push([driveOk, text, driveOk ? "" : b.refresh, "refresh"]);
  }
  const blocking = checks.some((c) => !c[0]);

  const steps = s.progress?.steps ?? stepsFor(s.mode, s.verify, s.alsoIso, s.menuOn);
  const cur = s.progress ? steps.indexOf(s.progress.step) : -1;
  const pct = s.done?.ok ? 100 : (s.progress?.percent ?? 0);
  const failed = s.build === "done" && s.done && !s.done.ok;
  const lit = Math.round((pct / 100) * 26);

  let title: string = s.mode === "disc" ? b.readyTitle : b.readyTitleFile;
  if (running) title = s.progress ? b.steps[s.progress.step] : b.steps.encode;
  else if (s.done?.ok) title = s.mode === "disc" ? b.doneDisc : b.doneFile;
  else if (s.done?.cancelled) title = b.cancelledTitle;
  else if (failed) title = b.failed;

  const stepState = (i: number) => {
    if (s.done?.ok) return "done";
    if (failed && !s.done?.cancelled && i === cur) return "err";
    if (cur < 0) return "wait";
    if (i < cur) return "done";
    if (i === cur && running) return "now";
    return "wait";
  };

  const onMain = () => {
    if (running) void cancelBuild();
    else if (!blocking) void startBuild();
  };
  const mainLabel = running ? b.cancel : s.done?.ok ? b.again[s.mode] : blocking ? b.fixFirst : b.start[s.mode];
  const canStart = app && !blocking && (s.mode !== "disc" || isWin || import.meta.env.DEV);

  return (
    <>
      <div className="head">
        <h1>
          {b.title} <b>{b.titleB}</b>
        </h1>
      </div>
      <div className="grid">
        <div className="col">
          <section className="card">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h2>{b.onDisc}</h2>
              <span className="mono muted">
                {fmtGb(plan?.totalBytes ?? 0)} {b.of} {fmtGb(plan?.capacityBytes ?? 0)} {t.disc.gb}
              </span>
            </div>
            <CapacityBar
              names={videos.map((v) => v.name)}
              sizes={plan?.sizes ?? []}
              usedBytes={plan?.totalBytes ?? 0}
              capacityBytes={plan?.capacityBytes ?? 0}
            />
            <div className="row" style={{ gap: "6px 16px" }}>
              {videos.map((v, i) => (
                <span className="row" style={{ gap: 6 }} key={v.id}>
                  <i className="sw" style={{ background: VIDEO_COLORS[i % VIDEO_COLORS.length] }} />
                  {v.name.replace(/\.[^.]+$/, "")}
                </span>
              ))}
            </div>
          </section>

          <section className="card">
            <h2>{b.quality}</h2>
            <div className="chips quality">
              {(
                [
                  ["best", b.qBest, `8 ${b.mbps}`],
                  ["auto", b.qAuto, `${plan && s.quality === "auto" ? fmtNum(plan.videoKbps / 1000) : "2–9"} ${b.mbps} · ${b.qAutoHint}`],
                  ["compact", b.qCompact, `4 ${b.mbps}`],
                ] as const
              ).map(([k, n, d]) => (
                <button key={k} className={`chip q ${s.quality === k ? "on" : ""}`} onClick={() => update({ quality: k })} disabled={running} aria-pressed={s.quality === k}>
                  <b>{n}</b>
                  <span className="muted">{d}</span>
                </button>
              ))}
            </div>
            <div className="mono muted" style={{ fontSize: 12 }}>
              {b.techLine(s.standard)}
            </div>
          </section>

          <section className="card">
            <h2>{b.checks}</h2>
            {checks.map(([ok, text, action, go], i) => (
              <div className="chk" key={i}>
                <Status kind={ok ? "ok" : "warn"} />
                <span style={{ flex: 1 }}>{text}</span>
                {action && go && (
                  <button className="btn sm" onClick={() => (go === "refresh" ? void refreshDrives() : onGo(go))} disabled={running}>
                    {action}
                  </button>
                )}
              </div>
            ))}
          </section>
        </div>

        <div className="col">
          <section className="card">
            <h2>{b.what}</h2>
            <div className="chips modes">
              {MODES.map(([k, n, d]) => (
                <button key={k} className={`chip opt ${s.mode === k ? "on" : ""}`} onClick={() => update({ mode: k })} disabled={running} aria-pressed={s.mode === k}>
                  {ICONS[k]}
                  <b>{n}</b>
                  <span className="muted">{d}</span>
                </button>
              ))}
            </div>
          </section>

          {s.mode === "disc" ? (
            <section className="card">
              <div className="row" style={{ justifyContent: "space-between" }}>
                <h2>{b.drive}</h2>
                <button className="btn sm" onClick={() => void refreshDrives()} disabled={s.drivesBusy || running || !app}>
                  {b.refresh}
                </button>
              </div>
              {!isWin && !import.meta.env.DEV ? (
                <div className="muted">{b.linuxBurn}</div>
              ) : s.drives === null || (s.drivesBusy && !s.drives.length) ? (
                <div className="muted">{app ? b.searching : b.browserOnly}</div>
              ) : !s.drives.length ? (
                <div className="muted">{b.noDrives}</div>
              ) : (
                <>
                  <select
                    className="inp"
                    aria-label={b.driveLabel}
                    value={s.driveId ?? ""}
                    onChange={(e) => update({ driveId: e.target.value })}
                    disabled={running}
                  >
                    {s.drives.map((d) => (
                      <option key={d.id} value={d.id}>
                        {[d.letter, d.name].filter(Boolean).join(" — ")}
                      </option>
                    ))}
                  </select>
                  {drive && (
                    <div className="chk">
                      <svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
                        <circle cx="12" cy="12" r="10" />
                        <circle cx="12" cy="12" r="3" />
                      </svg>
                      {drive.media === "dvd" && drive.blank ? (
                        <>
                          <span style={{ flex: 1 }}>
                            <b>{b.blankDisc(drive.kind ?? "DVD")}</b>
                            <br />
                            <span className="muted">
                              {fmtGb(drive.freeBytes)} {t.disc.gb} · {b.layers(drive.dualLayer)}
                            </span>
                          </span>
                          {driveOk && <span style={{ color: "var(--ok)" }}>{b.ready}</span>}
                        </>
                      ) : (
                        <span style={{ flex: 1 }}>
                          <b>
                            {drive.media === "none" ? b.noMedia : drive.media === "unsupported" ? b.unsupported(drive.kind ?? "") : b.notBlank}
                          </b>
                          <br />
                          <span className="muted">{drive.media === "dvd" ? b.notBlankHint : b.noMediaHint}</span>
                        </span>
                      )}
                    </div>
                  )}
                </>
              )}
              <label className="row">
                <input type="checkbox" checked={s.verify} onChange={(e) => update({ verify: e.target.checked })} disabled={running} />
                {b.verify}
              </label>
              <label className="row">
                <input type="checkbox" checked={s.alsoIso} onChange={(e) => update({ alsoIso: e.target.checked })} disabled={running} />
                {b.alsoIso}
              </label>
              {s.alsoIso && (
                <div className="row" style={{ flexWrap: "nowrap" }}>
                  <input className="inp mono path" readOnly value={s.isoPath} placeholder="…" />
                  <button className="btn" onClick={() => void chooseIsoPath()} disabled={running || !app}>
                    {s.isoPath ? b.choose : b.pickPlace}
                  </button>
                </div>
              )}
            </section>
          ) : (
            <section className="card">
              <h2>{b.saveTo}</h2>
              <div className="row" style={{ flexWrap: "nowrap" }}>
                <input className="inp mono path" readOnly value={s.mode === "iso" ? s.isoPath : s.folderPath} placeholder="…" />
                <button
                  className="btn"
                  onClick={() => void (s.mode === "iso" ? chooseIsoPath() : chooseFolder())}
                  disabled={running || !app}
                >
                  {(s.mode === "iso" ? s.isoPath : s.folderPath) ? b.choose : b.pickPlace}
                </button>
              </div>
              <div className="muted">{s.mode === "iso" ? b.isoHint(fmtGb(need || 0)) : b.folderHint}</div>
            </section>
          )}

          <section className="card">
            <div className="dash">
              {steps.map((st, i) => (
                <i key={st} className={i === cur && running ? "on" : ""} />
              ))}
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h2>{title}</h2>
              <span className="mono">{Math.floor(pct)}%</span>
            </div>
            <div className="blocks" role="progressbar" aria-valuenow={Math.floor(pct)} aria-valuemin={0} aria-valuemax={100}>
              {Array.from({ length: 26 }, (_, i) => (
                <i key={i} style={i < lit ? { background: FIRE[Math.min(5, Math.floor(i / 4.4))] } : undefined} />
              ))}
            </div>
            {running && s.progress && (
              <div className="muted">
                {s.progress.step === "encode" && s.progress.itemName
                  ? b.item(s.progress.item, s.progress.items, s.progress.itemName.replace(/\.[^.]+$/, "")) + " · "
                  : ""}
                {b.elapsed} {fmtDur(s.progress.elapsed)}
                {s.progress.remaining != null ? ` · ${b.left} ${mins(s.progress.remaining)}` : ""}
              </div>
            )}
            <div className="steps">
              {steps.map((st, i) => {
                const k = stepState(i);
                return (
                  <div className="step" key={st}>
                    <span
                      className="d"
                      style={k === "done" ? { background: "var(--acc)" } : k === "now" ? { background: "var(--acc)" } : k === "err" ? { background: "var(--err)" } : undefined}
                    />
                    <span style={{ flex: 1, color: k === "wait" ? "var(--mute)" : undefined }}>{b.steps[st]}</span>
                    <span className="muted mono" style={{ fontSize: 12 }}>
                      {k === "done" ? b.stDone : k === "now" ? b.stNow : k === "err" ? b.stErr : b.stWait}
                    </span>
                  </div>
                );
              })}
            </div>
            {s.done?.ok && (
              <div className="chk">
                <Status kind="ok" />
                <span style={{ flex: 1 }} className="breakable">
                  {s.mode === "disc" ? b.doneDiscText : `${s.mode === "iso" ? b.doneIsoText : b.doneFolderText} ${s.done.output ?? ""}`}
                </span>
              </div>
            )}
            {failed && s.done?.error && (
              <div className="chk">
                <Status kind="warn" />
                <span style={{ flex: 1 }} className="breakable">
                  {s.done.error}
                </span>
              </div>
            )}
            <button className={`btn ${running ? "" : "acc"} xl`} onClick={onMain} disabled={!running && !canStart}>
              {mainLabel}
            </button>
            {(running || s.done || s.log.length > 0) && (
              <button className="btn sm" onClick={() => setShowLog(!showLog)}>
                {showLog ? b.hideLog : b.showLog}
              </button>
            )}
            {showLog && <pre className="log">{s.log.slice(-200).join("\n")}</pre>}
          </section>
        </div>
      </div>
    </>
  );
}
