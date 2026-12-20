//! Пошук і перевірка вбудованих консольних інструментів.
//! ISO-образ і запис диска у Windows роблять служби самої системи (див. крейт `dvdino-imapi`).
//!
//! У зібраній програмі інструменти лежать у папці `tools` поруч із ресурсами
//! програми (їх кладе туди GitHub Actions). Під час розробки на Linux, якщо
//! папки немає, шукаємо інструменти в системному PATH.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::Manager;

#[derive(Serialize, Clone, Debug)]
pub struct ToolStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub found: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub error: Option<String>,
}

struct Tool {
    id: &'static str,
    name: &'static str,
    exe: &'static str,
    args: &'static [&'static str],
    /// Слово, яке має бути в рядку з версією.
    marker: &'static str,
}

const TOOLS: &[Tool] = &[
    Tool { id: "ffmpeg", name: "FFmpeg", exe: "ffmpeg", args: &["-hide_banner", "-version"], marker: "version" },
    Tool { id: "ffprobe", name: "FFprobe", exe: "ffprobe", args: &["-hide_banner", "-version"], marker: "version" },
    Tool { id: "dvdauthor", name: "dvdauthor", exe: "dvdauthor", args: &["-h"], marker: "version" },
    Tool { id: "spumux", name: "spumux", exe: "spumux", args: &["-h"], marker: "version" },
    // ISO у Windows робить сама система (IMAPI2FS), тож окрема програма потрібна лише в Linux.
    #[cfg(not(windows))]
    Tool { id: "genisoimage", name: "genisoimage", exe: "genisoimage", args: &["-version"], marker: "genisoimage" },
];

/// Папка `tools` усередині встановленої програми (якщо вона існує).
pub fn tools_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    let dir = app.path().resource_dir().ok()?.join("tools");
    dir.is_dir().then_some(dir)
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Повний шлях до інструмента: спершу вбудована папка, потім PATH.
pub fn resolve(dir: Option<&Path>, base: &str) -> Option<PathBuf> {
    let file = exe_name(base);
    if let Some(d) = dir {
        let p = d.join(&file);
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join(&file))
            .find(|p| p.is_file())
    })
}

/// Команда для запуску інструмента без чорного вікна консолі на Windows.
pub fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(dir) = path.parent() {
        // Інструменти з MSYS2 шукають свої DLL поруч із собою.
        c.current_dir(dir);
    }
    c
}

fn check_one(dir: Option<&Path>, tool: &Tool) -> ToolStatus {
    let mut st = ToolStatus {
        id: tool.id,
        name: tool.name,
        found: false,
        version: None,
        path: None,
        error: None,
    };
    let Some(path) = resolve(dir, tool.exe) else {
        st.error = Some(format!("{} not found", exe_name(tool.exe)));
        return st;
    };
    st.path = Some(path.display().to_string());

    let out = command(&path)
        .args(tool.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    match out {
        Ok(o) => {
            // dvdauthor і spumux пишуть версію в stderr і завершуються з кодом помилки,
            // тож дивимося на текст, а не на код завершення.
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            let line = text
                .lines()
                .map(str::trim)
                .find(|l| l.to_lowercase().contains(tool.marker));
            match line {
                Some(l) => {
                    st.found = true;
                    st.version = Some(l.chars().take(140).collect());
                }
                None => {
                    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                    st.error = Some(format!(
                        "started, but showed no version (code {:?}): {}",
                        o.status.code(),
                        first.chars().take(120).collect::<String>()
                    ));
                }
            }
        }
        Err(e) => st.error = Some(format!("doesn't start: {e}")),
    }
    st
}

pub fn check_all(dir: Option<&Path>) -> Vec<ToolStatus> {
    TOOLS.iter().map(|t| check_one(dir, t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tool_reports_error() {
        let t = Tool { id: "x", name: "x", exe: "dvdino-no-such-tool", args: &[], marker: "version" };
        let st = check_one(None, &t);
        assert!(!st.found);
        assert!(st.error.is_some());
    }

    #[test]
    fn lists_all_tools() {
        let ids: Vec<_> = check_all(None).into_iter().map(|s| s.id).collect();
        let mut want = vec!["ffmpeg", "ffprobe", "dvdauthor", "spumux"];
        if !cfg!(windows) {
            want.push("genisoimage");
        }
        assert_eq!(ids, want);
    }
}
