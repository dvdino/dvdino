import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { t } from "../i18n/uk";

type ToolStatus = {
  id: string;
  name: string;
  found: boolean;
  version: string | null;
  path: string | null;
  error: string | null;
};

type AppInfo = { version: string; os: string; arch: string; toolsDir: string | null };

const s = t.pages.settings;

// Лише для розробки: ?mock показує в браузері, як сторінка виглядатиме в програмі.
const MOCK = import.meta.env.DEV && new URLSearchParams(location.search).has("mock");
const MOCK_TOOLS: ToolStatus[] = [
  ["ffmpeg", "FFmpeg", "ffmpeg version n9.0-latest Copyright (c) 2000-2026 the FFmpeg developers"],
  ["ffprobe", "FFprobe", "ffprobe version n9.0-latest Copyright (c) 2007-2026 the FFmpeg developers"],
  ["dvdauthor", "dvdauthor", "DVDAuthor::dvdauthor, version 0.7.2+."],
  ["spumux", "spumux", "DVDAuthor::spumux, version 0.7.2+."],
  ["xorriso", "xorriso", "xorriso 1.5.8 : RockRidge filesystem manipulator, libburnia project."],
].map(([id, name, version]) => ({ id, name, version, found: true, path: null, error: null }));

export function SettingsPage() {
  const inApp = isTauri() || MOCK;
  const [tools, setTools] = useState<ToolStatus[] | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  const check = useCallback(async () => {
    if (!inApp) return;
    setBusy(true);
    if (MOCK) {
      setTools(MOCK_TOOLS);
      setInfo({ version: "0.1.0", os: "windows", arch: "x86_64", toolsDir: null });
      setBusy(false);
      return;
    }
    try {
      const [list, ai] = await Promise.all([
        invoke<ToolStatus[]>("check_tools"),
        invoke<AppInfo>("app_info"),
      ]);
      setTools(list);
      setInfo(ai);
    } finally {
      setBusy(false);
    }
  }, [inApp]);

  useEffect(() => {
    void check();
  }, [check]);

  const allOk = tools?.every((x) => x.found) ?? false;

  const copyReport = async () => {
    const lines = [
      `DVDino ${info?.version ?? "?"} · ${info?.os ?? "?"} ${info?.arch ?? ""}`,
      `tools: ${info?.toolsDir ?? "-"}`,
      ...(tools ?? []).map(
        (x) => `${x.found ? "OK " : "ERR"} ${x.name}: ${x.version ?? x.error ?? "-"} (${x.path ?? "-"})`,
      ),
    ];
    await navigator.clipboard.writeText(lines.join("\n"));
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <>
      <div className="head">
        <h1>{s.title}</h1>
      </div>
      <div className="grid">
        <section className="card">
          <div className="row">
            <h2 className="spacer">{s.tools}</h2>
            <button className="btn sm" onClick={check} disabled={!inApp || busy}>
              {busy ? s.checking : s.recheck}
            </button>
          </div>
          <div className="muted">{s.toolsHint}</div>
          {!inApp && <div className="chk"><b style={{ background: "var(--warn)" }}>!</b><span className="grow">{s.browserMode}</span></div>}
          {tools?.map((x) => (
            <div className="chk" key={x.id}>
              <b style={{ background: x.found ? "var(--ok)" : "var(--err)" }}>{x.found ? "✓" : "!"}</b>
              <span className="grow" style={{ display: "flex", flexDirection: "column" }}>
                <span>
                  <strong>{x.name}</strong> — {x.found ? s.found : s.missing}
                </span>
                <span className="ver mono" title={x.version ?? x.error ?? ""}>
                  {x.version ?? x.error}
                </span>
              </span>
            </div>
          ))}
          {tools && (
            <div className="row">
              <span className="spacer" style={{ color: allOk ? "var(--ok)" : "var(--warn)" }}>
                {allOk ? s.allOk : s.someMissing}
              </span>
              <button className="btn sm" onClick={copyReport}>
                {copied ? s.copied : s.copyReport}
              </button>
            </div>
          )}
        </section>

        <section className="card">
          <h2>{s.about}</h2>
          <dl className="kv">
            <dt>{s.version}</dt>
            <dd className="mono">{info?.version ?? "0.1.0"}</dd>
            <dt>{s.license}</dt>
            <dd>GPL-3.0</dd>
            <dt>{s.platform}</dt>
            <dd className="mono">{info ? `${info.os} · ${info.arch}` : "—"}</dd>
          </dl>
          <div className="muted">{s.credits}</div>
          <div className="muted">{s.later}</div>
        </section>
      </div>
    </>
  );
}
