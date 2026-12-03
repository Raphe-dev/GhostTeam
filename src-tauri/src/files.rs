//! Read-only file browsing for the side panel's Files tab, plus focusing a Chrome tab.
//! Only paths inside the vault or a bot's working folder can be listed or read.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::state::Hive;

#[derive(Serialize)]
pub struct FsEntry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub modified: i64,
}

#[derive(Serialize)]
pub struct FileView {
    pub path: String,
    /// "text" | "image" | "binary" | "too_large"
    pub kind: String,
    pub text: Option<String>,
    pub data_url: Option<String>,
    pub size: u64,
    pub modified: i64,
}

fn roots(hive: &Hive) -> Vec<PathBuf> {
    let mut r = vec![];
    if let Ok(v) = hive.vault() {
        for b in crate::vault::list_bots(&v) {
            r.push(PathBuf::from(b.resolved_cwd));
        }
        r.push(v);
    }
    for s in hive.sessions.lock().values() {
        r.push(PathBuf::from(s.info().cwd));
    }
    // Never the home folder itself (or `/`, `/Users`): a bot set to work in `~`, or a resumed Claude Code
    // session whose folder is gone (it falls back to `~`), must not open up everything under it.
    let home = dirs::home_dir().and_then(|h| h.canonicalize().ok());
    r.into_iter().filter_map(|p| p.canonicalize().ok()).filter(|p| p.parent().is_some() && home.as_ref().map(|h| !h.starts_with(p)).unwrap_or(true)).collect()
}

/// Folders and files that are never listed, read or opened through GhostTeam, whatever the roots are
/// (PLAN §3.4: never touch credentials). `~/.claude/projects` (read-only history) stays readable.
fn denied(p: &Path) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // .env files hold secrets; their committed templates (.env.example…) don't
    let env_template = [".example", ".sample", ".template", ".dist", ".defaults"].iter().any(|t| name.ends_with(t));
    if (name.starts_with(".env") && !env_template) || ext == "pem" || (name.starts_with("id_") && (ext.is_empty() || ext == "pub")) {
        return true;
    }
    let Some(home) = dirs::home_dir().and_then(|h| h.canonicalize().ok()) else { return false };
    // in a Claude Code profile (~/.claude, ~/.claude-work…, or the one picked in GhostTeam) only the login
    // and settings (which can carry API keys in "env") are off-limits; skills, agents, commands, CLAUDE.md
    // and history stay readable
    let profile_dir = p.strip_prefix(&home).ok().and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().starts_with(".claude")).unwrap_or(false)
        || p.starts_with(crate::env::claude_home());
    if profile_dir && (name.starts_with(".credentials") || name == ".claude.json" || (name.starts_with("settings") && ext == "json")) {
        return true;
    }
    [".ssh", ".aws", ".gnupg", ".config/gh", "Library/Keychains", ".claude.json"].iter().any(|d| p.starts_with(home.join(d)))
}

fn allowed(hive: &Hive, path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path).canonicalize().map_err(|_| "File not found".to_string())?;
    if denied(&p) {
        return Err("GhostTeam doesn't open credential or key files".into());
    }
    if roots(hive).iter().any(|r| p.starts_with(r)) {
        Ok(p)
    } else {
        Err("Only files inside the vault or a bot's working folder can be opened here".into())
    }
}

fn mtime(m: &std::fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

const SKIP: &[&str] = &[".git", ".DS_Store", "node_modules", "target", ".ghostteam", ".hive"];

pub fn list(hive: &Hive, dir: &str) -> Result<Vec<FsEntry>, String> {
    let d = allowed(hive, dir)?;
    let mut out: Vec<FsEntry> = std::fs::read_dir(&d)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| !SKIP.contains(&e.file_name().to_string_lossy().as_ref()) && !denied(&e.path()))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some(FsEntry { name: e.file_name().to_string_lossy().into(), path: e.path().to_string_lossy().into(), dir: m.is_dir(), size: m.len(), modified: mtime(&m) })
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

const IMAGES: &[(&str, &str)] = &[("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("gif", "image/gif"), ("webp", "image/webp"), ("svg", "image/svg+xml"), ("ico", "image/x-icon")];

pub fn read(hive: &Hive, path: &str) -> Result<FileView, String> {
    let p = allowed(hive, path)?;
    let m = std::fs::metadata(&p).map_err(|e| e.to_string())?;
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut v = FileView { path: p.to_string_lossy().into(), kind: "binary".into(), text: None, data_url: None, size: m.len(), modified: mtime(&m) };
    if let Some((_, mime)) = IMAGES.iter().find(|(e, _)| *e == ext) {
        if m.len() > 15_000_000 {
            v.kind = "too_large".into();
        } else {
            let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
            v.data_url = Some(format!("data:{mime};base64,{}", base64(&bytes)));
            v.kind = "image".into();
        }
        return Ok(v);
    }
    if m.len() > 3_000_000 {
        v.kind = "too_large".into();
        return Ok(v);
    }
    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
    if !bytes.iter().take(8192).any(|&b| b == 0) {
        if let Ok(s) = String::from_utf8(bytes) {
            v.kind = "text".into();
            v.text = Some(s);
        }
    }
    Ok(v)
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Brings the Chrome window holding this tab to the front and selects the tab.
/// Matches Chrome's tab id first (the one Claude in Chrome reports), then the URL.
pub fn focus_chrome_tab(tab_id: Option<i64>, url: Option<String>) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("Focusing a Chrome tab is only supported on macOS for now".into());
    }
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let id = tab_id.map(|i| i.to_string()).unwrap_or_default();
    let url = esc(url.as_deref().unwrap_or(""));
    let script = format!(
        r#"if application "Google Chrome" is not running then return "not running"
tell application "Google Chrome"
  set wantedId to "{id}"
  set wantedUrl to "{url}"
  repeat with pass from 1 to 2
    repeat with w in windows
      set i to 0
      repeat with t in tabs of w
        set i to i + 1
        set hit to false
        if pass is 1 then
          -- Chrome reports tab ids as text, and they're too large for AppleScript integers
          if wantedId is not "" and ((id of t) as text) is wantedId then set hit to true
        else
          if wantedUrl is not "" and (URL of t) starts with wantedUrl then set hit to true
        end if
        if hit then
          set active tab index of w to i
          set index of w to 1
          activate
          return "ok"
        end if
      end repeat
    end repeat
  end repeat
end tell
return "not found""#
    );
    let out = std::process::Command::new("osascript").arg("-e").arg(&script).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match said.as_str() {
        "ok" => Ok(()),
        "not running" => Err("Chrome isn't running".into()),
        "not found" => Err("That tab is no longer open in Chrome".into()),
        _ => {
            let err = String::from_utf8_lossy(&out.stderr);
            if err.contains("-1743") || err.contains("Not authorized") {
                Err("macOS blocked GhostTeam from controlling Chrome. Allow it in System Settings › Privacy & Security › Automation.".into())
            } else {
                Err(format!("Couldn't focus Chrome: {}", err.trim()))
            }
        }
    }
}

#[derive(Serialize, Clone)]
pub struct Editor {
    pub name: String,
    pub path: String,
    /// PNG data URL of the app icon, when it could be read
    pub icon: Option<String>,
}

/// Code editors and IDEs, matched against the app's name (prefix, case-insensitive).
const EDITORS: &[&str] = &[
    "Cursor", "Visual Studio Code", "Code - Insiders", "VSCodium", "Windsurf", "Antigravity", "Zed", "Kiro", "Trae", "Void", "Positron",
    "WebStorm", "PhpStorm", "IntelliJ IDEA", "PyCharm", "GoLand", "RustRover", "CLion", "Rider", "RubyMine", "DataGrip", "DataSpell", "Fleet", "Aqua", "Writerside",
    "Android Studio", "Xcode", "Sublime Text", "Nova", "BBEdit", "TextMate", "CotEditor", "MacVim", "Emacs", "Neovide", "Lapce", "Helix",
];

static EDITOR_CACHE: parking_lot::Mutex<Option<(std::time::Instant, Vec<Editor>)>> = parking_lot::Mutex::new(None);

/// Installed code editors and IDEs (macOS), found with Spotlight plus the usual Applications folders.
pub fn list_editors() -> Vec<Editor> {
    if let Some((at, list)) = EDITOR_CACHE.lock().as_ref() {
        if at.elapsed().as_secs() < 300 {
            return list.clone();
        }
    }
    let list = find_editors();
    *EDITOR_CACHE.lock() = Some((std::time::Instant::now(), list.clone()));
    list
}

#[cfg(target_os = "macos")]
fn find_editors() -> Vec<Editor> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut paths: Vec<PathBuf> = vec![];
    for dir in [PathBuf::from("/Applications"), home.join("Applications"), home.join("Applications/JetBrains Toolbox"), PathBuf::from("/Applications/Setapp")] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            paths.extend(rd.filter_map(Result::ok).map(|e| e.path()));
        }
    }
    if let Ok(out) = std::process::Command::new("mdfind").arg(r#"kMDItemContentType == "com.apple.application-bundle""#).output() {
        paths.extend(String::from_utf8_lossy(&out.stdout).lines().map(PathBuf::from));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for p in paths {
        let s = p.to_string_lossy();
        if p.extension().and_then(|e| e.to_str()) != Some("app") || s.contains(".app/") || s.contains("/.Trash/") || s.contains("/Library/") || s.contains("DerivedData") {
            continue;
        }
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if !EDITORS.iter().any(|e| lower.starts_with(&e.to_lowercase())) || !seen.insert(lower) {
            continue;
        }
        out.push(Editor { icon: app_icon(&p), name, path: s.into() });
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

#[cfg(not(target_os = "macos"))]
fn find_editors() -> Vec<Editor> {
    vec![]
}

/// The app's icon as a 64px PNG data URL, cached in GhostTeam's data folder.
#[cfg(target_os = "macos")]
fn app_icon(app: &Path) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    let get = |k: &str| {
        let o = std::process::Command::new("plutil").args(["-extract", k, "raw", "-o", "-"]).arg(&plist).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let file = get("CFBundleIconFile")?;
    let file = if file.ends_with(".icns") { file } else { format!("{file}.icns") };
    let src = app.join("Contents/Resources").join(&file);
    let id = get("CFBundleIdentifier").unwrap_or_else(|| app.file_stem().unwrap_or_default().to_string_lossy().into());
    let dir = crate::state::data_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    let png = dir.join(format!("{}.png", id.replace(['/', '\\'], "_")));
    let fresh = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if fresh(&png).is_none() || fresh(&png) < fresh(&src) {
        let ok = std::process::Command::new("sips").args(["-s", "format", "png", "-Z", "64"]).arg(&src).arg("--out").arg(&png).output().ok()?.status.success();
        if !ok {
            return None;
        }
    }
    Some(format!("data:image/png;base64,{}", base64(&std::fs::read(&png).ok()?)))
}

/// Lets the asset protocol (`convertFileSrc`: PDF and image previews in the Vault view) serve the vault and
/// nothing else. The static scope in tauri.conf.json is empty; `.ghostteam/` (tokens, archived transcripts) stays out.
pub fn scope_assets(hive: &Hive) {
    use tauri::Manager;
    if let Ok(v) = hive.vault() {
        let scope = hive.app.asset_protocol_scope();
        let _ = scope.allow_directory(&v, true);
        let _ = scope.forbid_directory(v.join(".ghostteam"), true);
    }
}

/// File types that run something when "opened with the default app".
const LAUNCHABLE: &[&str] = &[
    "app", "command", "tool", "terminal", "workflow", "scpt", "applescript", "pkg", "mpkg", "exe", "msi", "bat", "cmd", "com", "ps1", "vbs", "jar", "desktop", "appimage",
];

/// "Open with default app" for a file in the vault or a bot's working folder. Replaces the frontend
/// opener's `openPath`, so the opener plugin no longer needs a path scope: the same allowlist and
/// credential denylist as the Files panel apply, and programs or scripts are never launched.
#[tauri::command]
pub fn open_path(hive: tauri::State<'_, std::sync::Arc<Hive>>, path: String) -> Result<(), String> {
    let p = allowed(&hive, &path)?;
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if LAUNCHABLE.contains(&ext.as_str()) {
        return Err("GhostTeam doesn't launch programs or scripts. Use Reveal and open it yourself.".into());
    }
    use tauri_plugin_opener::OpenerExt;
    hive.app.opener().open_path(p.to_string_lossy().to_string(), None::<&str>).map_err(|e| e.to_string())
}

/// Open a file from a bot's folder in an app of the user's choice. With no `app`, the OS shows its own
/// app picker (macOS: a file chooser for applications, Windows: "Open with"). Returns the app that was picked,
/// so the next open can skip the picker. `project` (the repo root) is opened too, so IDEs open the folder.
pub fn open_with(hive: &Hive, path: &str, project: Option<&str>, app: Option<&str>) -> Result<Option<String>, String> {
    let file = allowed(hive, path)?;
    let project = project.map(|p| allowed(hive, p)).transpose()?;
    #[cfg(target_os = "macos")]
    {
        let app = match app {
            Some(a) => a.to_string(),
            None => {
                let out = std::process::Command::new("osascript")
                    .arg("-e")
                    .arg(r#"POSIX path of (choose file with prompt "Choose an app to open this file with:" of type {"com.apple.application-bundle"} default location (path to applications folder))"#)
                    .output()
                    .map_err(|e| e.to_string())?;
                let picked = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
                if picked.is_empty() {
                    return Ok(None); // cancelled
                }
                picked
            }
        };
        // only real application bundles
        let ap = Path::new(&app);
        if ap.extension().and_then(|e| e.to_str()) != Some("app") || !ap.is_dir() {
            return Err("That isn't an application".into());
        }
        let mut cmd = std::process::Command::new("open");
        cmd.arg("-a").arg(ap);
        if let Some(p) = &project {
            cmd.arg(p);
        }
        let st = cmd.arg(&file).status().map_err(|e| e.to_string())?;
        if !st.success() {
            return Err(format!("{} couldn't open the file", ap.file_stem().unwrap_or_default().to_string_lossy()));
        }
        Ok(Some(app))
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (app, project);
        std::process::Command::new("rundll32").arg("shell32.dll,OpenAs_RunDLL").arg(&file).spawn().map_err(|e| e.to_string())?;
        Ok(None)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app, project);
        std::process::Command::new("xdg-open").arg(&file).spawn().map_err(|e| e.to_string())?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore] // reads the real Applications folders: cargo test finds_installed_editors -- --ignored --nocapture
    fn finds_installed_editors() {
        for e in super::list_editors() {
            println!("{} · {} · icon {}", e.name, e.path, e.icon.as_ref().map(|i| i.len()).unwrap_or(0));
        }
    }

    #[test]
    fn credential_files_are_denied() {
        use std::path::Path;
        let home = dirs::home_dir().unwrap().canonicalize().unwrap();
        for p in [".claude/.credentials.json", ".claude/settings.json", ".claude.json", ".ssh/config", ".aws/credentials", ".gnupg/x", ".config/gh/hosts.yml", "Library/Keychains/login.keychain-db"] {
            assert!(super::denied(&home.join(p)), "{p} should be denied");
        }
        assert!(!super::denied(&home.join(".claude/projects/-repo/s.jsonl")));
        for p in [".claude/skills/x/SKILL.md", ".claude/agents/a.md", ".claude/CLAUDE.md", ".claude/commands/c.md"] {
            assert!(!super::denied(&home.join(p)), "{p} should be allowed");
        }
        assert!(super::denied(&home.join(".claude/settings.local.json")));
        for p in ["/w/.env", "/w/.env.local", "/w/key.pem", "/w/id_rsa", "/w/id_ed25519.pub"] {
            assert!(super::denied(Path::new(p)), "{p} should be denied");
        }
        for p in ["/w/src/id_utils.rs", "/w/README.md", "/w/environment.ts", "/w/.env.example", "/w/.env.sample"] {
            assert!(!super::denied(Path::new(p)), "{p} should be allowed");
        }
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(super::base64(b"Man"), "TWFu");
        assert_eq!(super::base64(b"Ma"), "TWE=");
        assert_eq!(super::base64(b"M"), "TQ==");
    }
}
