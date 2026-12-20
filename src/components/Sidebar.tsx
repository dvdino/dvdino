import icon from "../assets/icon.svg";
import { t } from "../i18n/uk";
import { DiscRing } from "./DiscRing";

export type View = "project" | "editor" | "burn" | "settings";

const VIEWS: [View, string][] = [
  ["project", t.nav.project],
  ["editor", t.nav.editor],
  ["burn", t.nav.burn],
  ["settings", t.nav.settings],
];

type Props = {
  view: View;
  onGo: (v: View) => void;
  projectName: string;
  usedBytes: number;
  capacityBytes: number;
  discType: "DVD-5" | "DVD-9";
};

export function Sidebar({ view, onGo, projectName, usedBytes, capacityBytes, discType }: Props) {
  return (
    <aside className="side">
      <div className="logo">
        <img src={icon} alt="" />
        {t.appName}
      </div>
      <div>
        <div className="lab">{t.navLabel}</div>
        <nav className="nav" aria-label={t.navLabel}>
          {VIEWS.map(([k, name]) => (
            <button
              key={k}
              className={view === k ? "on" : ""}
              aria-current={view === k ? "page" : undefined}
              onClick={() => onGo(k)}
            >
              <span className="d" />
              {name}
            </button>
          ))}
        </nav>
      </div>
      <div>
        <div className="lab">{t.projectLabel}</div>
        <div className="muted proj-name">{projectName}</div>
      </div>
      <DiscRing usedBytes={usedBytes} capacityBytes={capacityBytes} discType={discType} />
    </aside>
  );
}
