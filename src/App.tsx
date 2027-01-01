import { useEffect, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Sidebar, type View } from "./components/Sidebar";
import { MenuPage } from "./pages/MenuPage";
import { SettingsPage } from "./pages/SettingsPage";
import { ProjectPage } from "./pages/ProjectPage";
import { BurnPage } from "./pages/BurnPage";
import { addPaths, isVideoPath, refreshPlan, wireBuildEvents } from "./lib/actions";
import { readyVideos, useStore } from "./lib/store";
import { t } from "./i18n";

export function App() {
  // ?view=settings — лише для розробки, щоб відкрити потрібний розділ одразу.
  const [view, setView] = useState<View>(
    () =>
      ((import.meta.env.DEV && new URLSearchParams(location.search).get("view")) as View) ||
      (import.meta.env.VITE_DEMO === "1" ? "editor" : "project"),
  );
  const [dragOver, setDragOver] = useState(false);

  const name = useStore((s) => s.name);
  const disc = useStore((s) => s.disc);
  const quality = useStore((s) => s.quality);
  const plan = useStore((s) => s.plan);
  // Ключ для перерахунку: тривалості готових відео.
  const durKey = useStore((s) => readyVideos(s).map((v) => v.duration).join(","));
  // Рухомі меню теж займають місце на диску.
  const menuSecs = useStore((s) => (s.menuOn ? (s.menuStatus?.movingSecs ?? 0) : 0));

  useEffect(() => {
    void refreshPlan();
  }, [durKey, disc, quality, menuSecs]);

  useEffect(() => {
    let off: (() => void) | undefined;
    void wireBuildEvents().then((f) => (off = f));
    return () => off?.();
  }, []);

  // Перетягування файлів у вікно програми.
  useEffect(() => {
    if (!isTauri()) return;
    let off: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((e) => {
        const ev = e.payload;
        if (ev.type === "enter") setDragOver(ev.paths.some(isVideoPath));
        else if (ev.type === "leave") setDragOver(false);
        else if (ev.type === "drop") {
          setDragOver(false);
          if (ev.paths.some(isVideoPath)) {
            setView("project");
            void addPaths(ev.paths);
          }
        }
      })
      .then((f) => (off = f));
    return () => off?.();
  }, []);

  return (
    <div className="app">
      <Sidebar
        view={view}
        onGo={setView}
        projectName={name.trim() || t.untitled}
        usedBytes={plan?.totalBytes ?? 0}
        capacityBytes={plan?.capacityBytes ?? 0}
        discType={disc}
      />
      <main className="main">
        {view === "project" && <ProjectPage onGo={setView} dragOver={dragOver} />}
        {view === "editor" && <MenuPage onGo={setView} />}
        {view === "burn" && <BurnPage onGo={setView} />}
        {view === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
