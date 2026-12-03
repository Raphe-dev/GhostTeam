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

// ───────────── Claude Code profiles ─────────────
// A profile is a Claude Code config folder (login, settings, session history). `~/.claude` is the default;
// others are used through `CLAUDE_CONFIG_DIR`, often behind a shell alias like `claude-work`.

static CLAUDE_HOME: parking_lot::RwLock<Option<std::path::PathBuf>> = parking_lot::RwLock::new(None);

pub fn default_claude_home() -> std::path::PathBuf {
    dirs::home_dir().unwrap_or_default().join(".claude")
}

/// The profile GhostTeam uses (set from the config at startup). Unset: `CLAUDE_CONFIG_DIR` if this
/// process has one (the statusline helper runs inside a bot's session), else `~/.claude`.
pub fn claude_home() -> std::path::PathBuf {
    if let Some(p) = CLAUDE_HOME.read().clone() {
        return p;
    }
    std::env::var("CLAUDE_CONFIG_DIR").ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from).unwrap_or_else(default_claude_home)
}

pub fn set_claude_home(dir: Option<std::path::PathBuf>) {
    *CLAUDE_HOME.write() = dir;
}

/// The profile to hand to a `claude` process: `None` means the default `~/.claude`.
pub fn claude_config_dir() -> Option<String> {
    let h = claude_home();
    (!same_dir(&h, &default_claude_home())).then(|| h.to_string_lossy().to_string())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

#[derive(Serialize, Clone)]
pub struct ClaudeProfile {
    /// alias name (`claude-work`), else the folder name; "claude" for the default
    pub name: String,
    pub dir: String,
    pub default: bool,
    pub active: bool,
}

/// Expands `$HOME`, `${HOME}` and a leading `~`, and strips quotes.
fn expand(v: &str, home: &Path) -> std::path::PathBuf {
    let v = v.trim().trim_matches(|c| c == '"' || c == '\'' );
    let h = home.to_string_lossy();
    let v = v.replace("${HOME}", &h).replace("$HOME", &h);
    match v.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if v == "~" => home.to_path_buf(),
        None => std::path::PathBuf::from(v),
    }
}

/// `CLAUDE_CONFIG_DIR=…` in the shell's startup files: `(alias name, folder)`.
fn shell_profiles(home: &Path) -> Vec<(Option<String>, std::path::PathBuf)> {
    let mut out = vec![];
    for f in [".zshrc", ".zprofile", ".zshenv", ".bashrc", ".bash_profile", ".profile", ".aliases", ".bash_aliases", ".config/fish/config.fish"] {
        let Ok(text) = std::fs::read_to_string(home.join(f)) else { continue };
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            let Some(i) = line.find("CLAUDE_CONFIG_DIR=") else { continue };
            let rest = &line[i + "CLAUDE_CONFIG_DIR=".len()..];
            let rest = rest.trim_start_matches(['"', '\'']);
            let val: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '"' && *c != '\'' && *c != ';').collect();
            if val.is_empty() {
                continue;
            }
            // alias claude-work='CLAUDE_CONFIG_DIR=… claude'  ·  alias claude-work "…" (fish)
            let name = line.strip_prefix("alias ").map(|a| a.split(['=', ' ']).next().unwrap_or("").trim().to_string()).filter(|n| !n.is_empty());
            out.push((name, expand(&val, home)));
        }
    }
    out
}

/// Every Claude Code profile found on this machine: the default, the ones set up in shell aliases,
/// and `~/.claude-*` folders that hold a session history.
pub fn find_profiles() -> Vec<ClaudeProfile> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut found: Vec<(Option<String>, std::path::PathBuf)> = vec![(Some("claude".into()), default_claude_home())];
    found.extend(shell_profiles(&home));
    if let Ok(rd) = std::fs::read_dir(&home) {
        let mut extra: Vec<_> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                (n.starts_with(".claude-") || n.starts_with(".claude_")) && p.join("projects").is_dir()
            })
            .map(|p| (None, p))
            .collect();
        extra.sort_by(|a, b| a.1.cmp(&b.1));
        found.extend(extra);
    }
    let active = claude_home();
    let default = default_claude_home();
    let mut out: Vec<ClaudeProfile> = vec![];
    let mut seen: Vec<std::path::PathBuf> = vec![];
    for (name, dir) in found {
        if !dir.is_dir() {
            continue;
        }
        let real = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if let Some(i) = seen.iter().position(|s| *s == real) {
            // keep the first entry, but an alias name beats a bare folder name
            if let (Some(n), true) = (name, out[i].name.starts_with('.')) {
                out[i].name = n;
            }
            continue;
        }
        seen.push(real);
        let is_default = same_dir(&dir, &default);
        out.push(ClaudeProfile {
            name: name.unwrap_or_else(|| dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
            dir: dir.to_string_lossy().to_string(),
            default: is_default,
            active: same_dir(&dir, &active),
        });
    }
    out
}

/// A profile folder, only if it's one `find_profiles` lists (so the UI can't point GhostTeam anywhere else).
pub fn known_profile(dir: &str) -> Option<std::path::PathBuf> {
    find_profiles().into_iter().find(|p| same_dir(Path::new(&p.dir), Path::new(dir))).map(|p| std::path::PathBuf::from(p.dir))
}

#[derive(Serialize, Clone)]
pub struct ClaudeInstall {
    pub path: String,
    pub version: Option<String>,
}

/// Every `claude` binary we can find: each PATH entry plus the usual install folders,
/// deduplicated by where they really point (symlinks to the same file count once).
pub fn find_all_claude(path: &str) -> Vec<ClaudeInstall> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut dirs: Vec<std::path::PathBuf> = path.split(if cfg!(windows) { ';' } else { ':' }).map(std::path::PathBuf::from).collect();
    for d in [".claude/local", ".local/bin", ".npm-global/bin", ".bun/bin", ".volta/bin", ".yarn/bin"] {
        dirs.push(home.join(d));
    }
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/usr/local/bin".into());
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for dir in dirs {
        for name in ["claude", "claude.exe", "claude.cmd"] {
            let p = dir.join(name);
            if !p.is_file() {
                continue;
            }
            let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if !seen.insert(real) {
                continue;
            }
            let s = p.to_string_lossy().to_string();
            let v = version(&s, path);
            out.push(ClaudeInstall { path: s, version: v });
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_aliases_become_profiles() {
        let home = std::env::temp_dir().join(format!("gt-prof-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            home.join(".zshrc"),
            "# alias old='CLAUDE_CONFIG_DIR=$HOME/.claude-old claude'\nalias claude-work='CLAUDE_CONFIG_DIR=$HOME/.claude-work claude'\nexport CLAUDE_CONFIG_DIR=\"~/cfg/claude\"\n",
        )
        .unwrap();
        let got = shell_profiles(&home);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], (Some("claude-work".into()), home.join(".claude-work")));
        assert_eq!(got[1], (None, home.join("cfg/claude")));
        std::fs::remove_dir_all(home).ok();
    }
}
