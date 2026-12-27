//! Перевірки меню перед записом: що кожна кнопка щось робить, усе в безпечній зоні,
//! кнопки не накладаються одна на одну і їх не забагато.

use crate::layout::{ItemKind, Page, MAX_BUTTONS, SAFE};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ProblemKind {
    NoAction,
    OutsideSafe,
    Overlap,
    NoButtons,
    TooManyButtons,
    /// Свій шрифт не знайдено — показано Manrope (не заважає записати диск).
    MissingFont,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub kind: ProblemKind,
    /// Сторінка ("s:main", "c:0:1"…).
    pub page: String,
    pub page_name: String,
    /// Елемент задуму, якщо проблема в ньому.
    pub el: Option<String>,
    pub label: String,
    /// Чи не дасть записати диск.
    pub blocks: bool,
}

/// Усі проблеми всіх сторінок.
pub fn check(pages: &[Page]) -> Vec<Problem> {
    let mut out = Vec::new();
    for p in pages {
        let mut add = |kind: ProblemKind, el: Option<String>, label: &str, blocks: bool| {
            out.push(Problem { kind, page: p.key.clone(), page_name: p.name.clone(), el, label: label.to_string(), blocks })
        };
        if p.buttons.is_empty() {
            add(ProblemKind::NoButtons, None, "", true);
        }
        if p.buttons.len() > MAX_BUTTONS {
            add(ProblemKind::TooManyButtons, None, &p.buttons.len().to_string(), true);
        }
        for it in &p.items {
            if it.kind == ItemKind::Grid {
                continue;
            }
            if it.missing_font {
                add(ProblemKind::MissingFont, it.el.clone(), &it.label, false);
            }
            if it.button.is_some() && it.target.is_none() {
                add(ProblemKind::NoAction, it.el.clone(), &it.label, true);
            }
            // Для кнопки глави міряємо сам кадр і підпис, без рамки підсвітки.
            let r = match &it.thumb {
                Some(t) => crate::model::Rect { x: t.rect.x, y: t.rect.y, w: t.rect.w, h: it.y + it.h - 8.0 - t.rect.y },
                None => it.rect(),
            };
            let out_of =
                r.x < SAFE.x - 0.5 || r.y < SAFE.y - 0.5 || r.x + r.w > SAFE.x + SAFE.w + 0.5 || r.y + r.h > SAFE.y + SAFE.h + 0.5;
            if out_of {
                add(ProblemKind::OutsideSafe, it.el.clone(), &it.label, false);
            }
        }
        for (a, &i) in p.buttons.iter().enumerate() {
            for &j in &p.buttons[a + 1..] {
                let (r, s) = (p.items[i].rect(), p.items[j].rect());
                if r.x < s.x + s.w - 1.0 && s.x < r.x + r.w - 1.0 && r.y < s.y + s.h - 1.0 && s.y < r.y + r.h - 1.0 {
                    let label = format!("{} / {}", p.items[i].label, p.items[j].label);
                    add(ProblemKind::Overlap, p.items[j].el.clone().or(p.items[i].el.clone()), &label, true);
                }
            }
        }
    }
    out
}
