import { useState } from "react";
import { Sidebar, type View } from "./components/Sidebar";
import { Placeholder } from "./pages/Placeholder";
import { SettingsPage } from "./pages/SettingsPage";
import { t } from "./i18n/uk";

export function App() {
  // ?view=settings — лише для розробки, щоб відкрити потрібний розділ одразу.
  const [view, setView] = useState<View>(
    () => ((import.meta.env.DEV && new URLSearchParams(location.search).get("view")) as View) || "project",
  );
  const p = t.pages;

  return (
    <div className="app">
      <Sidebar view={view} onGo={setView} projectName={t.untitled} usedGb={0} discType="DVD-5" />
      <main className="main">
        {view === "project" && <Placeholder {...p.project} stage={2} />}
        {view === "editor" && <Placeholder {...p.editor} stage={3} />}
        {view === "burn" && <Placeholder {...p.burn} stage={2} />}
        {view === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
