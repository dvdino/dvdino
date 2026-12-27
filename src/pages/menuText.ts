// Тексти перевірок меню (ті самі для редактора і сторінки збірки).
import { t } from "../i18n";
import type { Problem } from "../lib/api";

const e = t.pages.editor;

export function problemText(p: Problem): string {
  switch (p.kind) {
    case "noAction":
      return e.chkNoAction(p.label, p.pageName);
    case "outsideSafe":
      return e.chkOutside(p.label, p.pageName);
    case "overlap":
      return e.chkOverlap(p.label, p.pageName);
    case "noButtons":
      return e.chkNoButtons(p.pageName);
    case "tooManyButtons":
      return e.chkTooMany(p.label, p.pageName);
    case "missingFont":
      return e.chkFont(p.label, p.pageName);
  }
}
