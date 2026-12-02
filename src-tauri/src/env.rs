//! Environment discovery: PATH of the login shell, the `claude` binary, tool checks.

use serde::Serialize;
use std::path::Path;
use std::process::Command;

/// GUI apps on macOS start with a minimal PATH; ask the user's login shell for the real one.
pub fn login_path() -> String {
    let fallback = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return fallback;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let out = Command::new(&shell)
        .args(["-ilc", "printf '__GHOSTTEAM__%s__GHOSTTEAM__' \"$PATH\""])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let mut path = match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).to_string();
            s.split("__GHOSTTEAM__").nth(1).map(|p| p.to_string()).unwrap_or(fallback)
        }
        Err(_) => fallback,
    };
    // make sure common install dirs are present
    let home = dirs::home_dir().unwrap_or_default();
    for extra in [home.join(".local/bin"), home.join(".claude/local"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()] {
        let e = extra.to_string_lossy().to_string();
        if !path.split(':').any(|p| p == e) {
            path.push(':');
            path.push_str(&e);
        }
    }
    path
}

pub fn which(bin: &str, path: &str) -> Option<String> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    for dir in path.split(sep) {
        for name in [bin.to_string(), format!("{bin}.exe"), format!("{bin}.cmd")] {
            let p = Path::new(dir).join(&name);
            if p.is_file() {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

pub fn find_claude(path: &str) -> Option<String> {
    which("claude", path)
}

fn version(bin: &str, path: &str) -> Option<String> {
    let out = Command::new(bin).arg("--version").env("PATH", path).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s.lines().next().unwrap_or("").to_string()) }
}

#[derive(Serialize)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
    pub optional: bool,
    pub help: Option<String>,
}

pub fn env_check(path: &str, claude_bin: &Option<String>) -> Vec<Check> {
    let mut out = vec![];
    let claude_v = claude_bin.as_ref().and_then(|b| version(b, path));
    out.push(Check {
        id: "claude".into(),
        label: "Claude Code CLI".into(),
        ok: claude_v.is_some(),
        detail: claude_v.clone().map(|v| format!("{v} · {}", claude_bin.clone().unwrap_or_default())).unwrap_or_else(|| "Not found on PATH".into()),
        optional: false,
        help: Some("https://code.claude.com/docs".into()),
    });
    let git_v = which("git", path).and_then(|b| version(&b, path));
    out.push(Check { id: "git".into(), label: "git".into(), ok: git_v.is_some(), detail: git_v.unwrap_or_else(|| "Not found".into()), optional: false, help: None });
    let gh_v = which("gh", path).and_then(|b| version(&b, path));
    out.push(Check { id: "gh".into(), label: "GitHub CLI (for PRs)".into(), ok: gh_v.is_some(), detail: gh_v.unwrap_or_else(|| "Not installed".into()), optional: true, help: Some("https://cli.github.com".into()) });
    let home = dirs::home_dir().unwrap_or_default();
    let chrome = ["/Applications/Google Chrome.app"].iter().any(|p| Path::new(p).exists())
        || which("google-chrome", path).is_some()
        || which("chrome", path).is_some();
    out.push(Check { id: "chrome".into(), label: "Google Chrome".into(), ok: chrome, detail: if chrome { "Installed — bots with Chrome on use the Claude in Chrome extension".into() } else { "Not found".into() }, optional: true, help: Some("https://claude.ai/chrome".into()) });
    let obsidian = Path::new("/Applications/Obsidian.app").exists() || which("obsidian", path).is_some() || home.join("AppData/Local/Obsidian").exists();
    out.push(Check { id: "obsidian".into(), label: "Obsidian".into(), ok: obsidian, detail: if obsidian { "Installed".into() } else { "Not installed — the vault still works as plain Markdown".into() }, optional: true, help: Some("https://obsidian.md".into()) });
    out
}

pub fn ntfy(topic: &str, title: &str, body: &str) {
    let url = if topic.starts_with("http") { topic.to_string() } else { format!("https://ntfy.sh/{topic}") };
    let _ = Command::new("curl").args(["-s", "-m", "10", "-H", &format!("Title: {title}"), "--data-binary", body, &url]).output();
}
