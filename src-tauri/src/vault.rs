//! The Obsidian-compatible vault: bots, files, frontmatter.

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

macro_rules! tpl {
    ($p:literal) => {
        include_str!(concat!("../../templates/vault/", $p))
    };
}

const WELCOME: &str = tpl!("Welcome.md");
const MEMORY: &str = tpl!("MEMORY.md");
const COMMON: &str = tpl!("CLAUDE_COMMON.md");
pub const STARTERS: &[(&str, &str, &str)] = &[
    ("Orchestrator", tpl!("bots/Orchestrator/Bot.md"), tpl!("bots/Orchestrator/CLAUDE.md")),
    ("Coder", tpl!("bots/Coder/Bot.md"), tpl!("bots/Coder/CLAUDE.md")),
    ("Reviewer", tpl!("bots/Reviewer/Bot.md"), tpl!("bots/Reviewer/CLAUDE.md")),
    ("Researcher", tpl!("bots/Researcher/Bot.md"), tpl!("bots/Researcher/CLAUDE.md")),
    ("Ops", tpl!("bots/Ops/Bot.md"), tpl!("bots/Ops/CLAUDE.md")),
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotProfile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
    #[serde(default)]
    pub chrome: bool,
    #[serde(default)]
    pub orchestrator: bool,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub projects: Vec<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bot {
    pub id: String,
    pub dir: String,
    pub profile: BotProfile,
    pub description: String,
    pub resolved_cwd: String,
    pub has_session: bool,
}

pub fn split_frontmatter(s: &str) -> (Option<&str>, &str) {
    let s2 = s.strip_prefix('\u{feff}').unwrap_or(s);
    if let Some(rest) = s2.strip_prefix("---\n").or_else(|| s2.strip_prefix("---\r\n")) {
        if let Some(end) = rest.find("\n---") {
            let fm = &rest[..end];
            let after = &rest[end + 4..];
            let body = after.trim_start_matches(['\r', '\n']);
            return (Some(fm), body);
        }
    }
    (None, s2)
}

pub fn frontmatter_json(s: &str) -> serde_json::Value {
    split_frontmatter(s)
        .0
        .and_then(|fm| serde_yaml::from_str::<serde_json::Value>(fm).ok())
        .unwrap_or(serde_json::Value::Null)
}

/// Joins a vault-relative path (or an absolute path inside the vault) onto the vault root.
/// Only plain names are accepted after the root: any `..`, root (`/`, `\`) or drive prefix (`C:`)
/// component is refused, so the result can never point outside the vault.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    const OUTSIDE: &str = "Path is outside the vault";
    let p = Path::new(rel);
    // an absolute path must start with the vault root; what follows is checked like a relative path
    // (strip_prefix is component-wise, so "/vault/../etc" leaves "../etc", which is refused below)
    let rest = if p.is_absolute() { p.strip_prefix(root).map_err(|_| OUTSIDE.to_string())? } else { p };
    let mut out = root.to_path_buf();
    for c in rest.components() {
        match c {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return Err(OUTSIDE.into()),
        }
    }
    Ok(out)
}

pub fn valid_bot_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
}

/// Refuses bot ids that could escape `Bots/` (separators, `..`, absolute paths, drive prefixes): ids
/// come from the UI and are joined onto paths. A bot id is its folder name, so any single plain name
/// is accepted (existing folders made outside GhostTeam keep working); new bots still use `valid_bot_name`.
pub fn check_bot_id(id: &str) -> Result<(), String> {
    let single_name = !id.is_empty()
        && id.len() <= 255
        && !id.contains(['/', '\\', ':', '\0'])
        && matches!(Path::new(id).components().collect::<Vec<_>>().as_slice(), [Component::Normal(_)]);
    if single_name {
        Ok(())
    } else {
        Err(format!("Invalid bot name: {id}"))
    }
}

/// A bot's display name must not clash with another bot's name or folder (the Orchestrator looks bots up by either).
pub fn check_name_free(vault: &Path, name: &str, except_id: Option<&str>) -> Result<(), String> {
    if name.chars().count() > 40 {
        return Err("Keep the name under 40 characters.".into());
    }
    let n = name.to_lowercase();
    match list_bots(vault).into_iter().find(|b| Some(b.id.as_str()) != except_id && (b.id.to_lowercase() == n || b.profile.name.to_lowercase() == n)) {
        Some(_) => Err(format!("A bot named {name} already exists")),
        None => Ok(()),
    }
}

fn fill(t: &str, vault: &Path, bot_dir: &Path, name: &str) -> String {
    t.replace("{{VAULT}}", &vault.to_string_lossy())
        .replace("{{BOT_DIR}}", &bot_dir.to_string_lossy())
        .replace("{{NAME}}", name)
}

pub fn init_vault(vault: &Path, starters: &[String]) -> Result<(), String> {
    for d in ["Bots", "Projects", "Schedules", "Files", "Archive/Sessions", ".ghostteam/sessions", ".ghostteam/settings"] {
        std::fs::create_dir_all(vault.join(d)).map_err(|e| e.to_string())?;
    }
    let welcome = vault.join("Welcome.md");
    if !welcome.exists() {
        std::fs::write(welcome, WELCOME).map_err(|e| e.to_string())?;
    }
    for (name, bot_md, claude_md) in STARTERS {
        if starters.iter().any(|s| s == name) {
            write_bot(vault, name, bot_md, claude_md, false)?;
        }
    }
    Ok(())
}

/// Writes a bot folder. `claude_md` is the identity part; the common GhostTeam section is appended.
pub fn write_bot(vault: &Path, name: &str, bot_md: &str, claude_md: &str, overwrite: bool) -> Result<PathBuf, String> {
    if !valid_bot_name(name) {
        return Err(format!("Invalid bot name: {name}"));
    }
    let dir = vault.join("Bots").join(name);
    if dir.join("Bot.md").exists() && !overwrite {
        return Ok(dir);
    }
    for d in ["Journal", "Reports", "Inbox", "Notes"] {
        std::fs::create_dir_all(dir.join(d)).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join("Bot.md"), bot_md).map_err(|e| e.to_string())?;
    let claude = format!("{}\n{}", claude_md.trim_end(), fill(COMMON, vault, &dir, name));
    std::fs::write(dir.join("CLAUDE.md"), claude).map_err(|e| e.to_string())?;
    if !dir.join("MEMORY.md").exists() {
        std::fs::write(dir.join("MEMORY.md"), fill(MEMORY, vault, &dir, name)).map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

pub fn render_bot_md(profile: &BotProfile, description: &str) -> String {
    let mut map = serde_json::to_value(profile).unwrap();
    if let Some(o) = map.as_object_mut() {
        o.insert("type".into(), "bot".into());
        o.retain(|_, v| !v.is_null());
    }
    let yaml = serde_yaml::to_string(&map).unwrap_or_default();
    format!("---\n{}---\n{}\n", yaml, description.trim())
}

/// "Deletes" a bot by moving its folder (memory, reports, journal) to `Archive/Bots/`, so nothing is lost.
/// Returns the archive path, relative to the vault.
pub fn archive_bot(vault: &Path, id: &str) -> Result<String, String> {
    check_bot_id(id)?;
    let dir = vault.join("Bots").join(id);
    if !dir.join("Bot.md").exists() {
        return Err(format!("No bot {id}"));
    }
    let base = vault.join("Archive").join("Bots");
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let mut name = id.to_string();
    if base.join(&name).exists() {
        name = format!("{id} {}", chrono::Local::now().format("%Y-%m-%d %H%M%S"));
    }
    std::fs::rename(&dir, base.join(&name)).map_err(|e| e.to_string())?;
    Ok(format!("Archive/Bots/{name}"))
}

// ───────────── teams ─────────────
// A team is a folder `Teams/<id>/` with `Team.md` (name, order) and a shared `MEMORY.md`.
// A bot joins with `team: <id>` in its Bot.md. Deleting a team removes only Team.md: its memory stays on disk.

#[derive(Debug, Clone, Serialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub order: i64,
    pub dir: String,
}

const TEAM_MEMORY: &str = "# {{NAME}}: team memory\n\n\
Shared by every bot on this team, loaded at the start of each of their sessions. Keep here what all of them should know \
about this business or area: what it is, products and customers, brand voice, tools in use (never passwords or keys), \
decisions and conventions. Each bot's own working notes stay in its own MEMORY.md.\n";

pub fn list_teams(vault: &Path) -> Vec<Team> {
    let mut out: Vec<Team> = std::fs::read_dir(vault.join("Teams"))
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| read_team(vault, &e.file_name().to_string_lossy()).ok()).collect())
        .unwrap_or_default();
    out.sort_by_key(|t| (t.order, t.name.to_lowercase()));
    out
}

pub fn read_team(vault: &Path, id: &str) -> Result<Team, String> {
    if !valid_bot_name(id) {
        return Err(format!("Invalid team: {id}"));
    }
    let dir = vault.join("Teams").join(id);
    let s = std::fs::read_to_string(dir.join("Team.md")).map_err(|e| format!("{id}: {e}"))?;
    let fm = frontmatter_json(&s);
    Ok(Team {
        id: id.to_string(),
        name: fm.get("name").and_then(|v| v.as_str()).filter(|n| !n.trim().is_empty()).unwrap_or(id).to_string(),
        order: fm.get("order").and_then(|v| v.as_i64()).unwrap_or(0),
        dir: dir.to_string_lossy().to_string(),
    })
}

fn write_team_md(dir: &Path, name: &str, order: i64) -> Result<(), String> {
    let yaml = serde_yaml::to_string(&serde_json::json!({ "type": "team", "name": name, "order": order })).unwrap_or_default();
    std::fs::write(dir.join("Team.md"), format!("---\n{yaml}---\nBots on this team share [[MEMORY]].\n")).map_err(|e| e.to_string())
}

/// Creates a team. Re-creating a deleted team's name brings its old memory back.
pub fn create_team(vault: &Path, name: &str) -> Result<Team, String> {
    let name = name.trim();
    let id: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_').collect::<String>().trim().chars().take(40).collect();
    if !valid_bot_name(&id) {
        return Err("Give the team a name with letters or numbers.".into());
    }
    let dir = vault.join("Teams").join(&id);
    if dir.join("Team.md").exists() {
        return Err(format!("There's already a team called {name}."));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let order = list_teams(vault).iter().map(|t| t.order).max().unwrap_or(0) + 1;
    write_team_md(&dir, name, order)?;
    if !dir.join("MEMORY.md").exists() {
        std::fs::write(dir.join("MEMORY.md"), TEAM_MEMORY.replace("{{NAME}}", name)).map_err(|e| e.to_string())?;
    }
    read_team(vault, &id)
}

pub fn save_team(vault: &Path, id: &str, name: &str, order: i64) -> Result<Team, String> {
    let t = read_team(vault, id)?;
    let name = if name.trim().is_empty() { t.name } else { name.trim().to_string() };
    write_team_md(Path::new(&t.dir), &name, order)?;
    read_team(vault, id)
}

/// Removes the team (its Team.md). The folder and its MEMORY.md are kept.
pub fn delete_team(vault: &Path, id: &str) -> Result<(), String> {
    let t = read_team(vault, id)?;
    std::fs::remove_file(Path::new(&t.dir).join("Team.md")).map_err(|e| e.to_string())
}

/// The team a bot belongs to, if that team still exists.
pub fn team_of(vault: &Path, bot: &Bot) -> Option<Team> {
    let id = bot.profile.extra.get("team")?.as_str()?;
    read_team(vault, id).ok()
}

pub fn project_path(vault: &Path, project: &str) -> Option<String> {
    let name = project.trim_start_matches("[[").trim_end_matches("]]");
    let s = std::fs::read_to_string(vault.join("Projects").join(format!("{name}.md"))).ok()?;
    frontmatter_json(&s).get("path").and_then(|p| p.as_str()).map(|s| s.to_string())
}

pub fn read_bot(vault: &Path, id: &str) -> Result<Bot, String> {
    check_bot_id(id)?;
    let dir = vault.join("Bots").join(id);
    let s = std::fs::read_to_string(dir.join("Bot.md")).map_err(|e| format!("{id}: {e}"))?;
    let (fm, body) = split_frontmatter(&s);
    let mut profile: BotProfile = fm.and_then(|f| serde_yaml::from_str(f).ok()).unwrap_or_default();
    if profile.name.is_empty() {
        profile.name = id.to_string();
    }
    profile.extra.remove("type");
    let resolved_cwd = profile
        .cwd
        .clone()
        .filter(|c| Path::new(c).is_dir())
        .or_else(|| profile.projects.iter().find_map(|p| project_path(vault, p)).filter(|c| Path::new(c).is_dir()))
        .unwrap_or_else(|| dir.to_string_lossy().to_string());
    let has_session = vault.join(".ghostteam/sessions").join(format!("{id}.json")).exists();
    Ok(Bot { id: id.to_string(), dir: dir.to_string_lossy().to_string(), profile, description: body.to_string(), resolved_cwd, has_session })
}

pub fn list_bots(vault: &Path) -> Vec<Bot> {
    let mut bots: Vec<Bot> = std::fs::read_dir(vault.join("Bots"))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().join("Bot.md").exists())
                .filter_map(|e| read_bot(vault, &e.file_name().to_string_lossy()).ok())
                .collect()
        })
        .unwrap_or_default();
    bots.sort_by_key(|b| (!b.profile.orchestrator, b.profile.name.to_lowercase()));
    bots
}

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub modified: i64,
    pub children: Vec<Entry>,
}

pub fn tree(root: &Path, rel: &Path, depth: usize) -> Vec<Entry> {
    let dir = root.join(rel);
    let mut out: Vec<Entry> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    !n.starts_with('.') && n != "node_modules"
                })
                .map(|e| {
                    let p = rel.join(e.file_name());
                    let md = e.metadata().ok();
                    let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    Entry {
                        name: e.file_name().to_string_lossy().to_string(),
                        path: p.to_string_lossy().to_string(),
                        dir: is_dir,
                        size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                        modified: md
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0),
                        children: if is_dir && depth > 0 { tree(root, &p, depth - 1) } else { vec![] },
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
    out
}

#[derive(Serialize, Clone)]
pub struct Report {
    pub bot: String,
    pub folder: String,
    pub name: String,
    pub path: String,
    pub modified: i64,
    pub meta: serde_json::Value,
    pub excerpt: String,
}

pub fn read_report(vault: &Path, bot: &str, folder: &str, name: &str) -> Option<Report> {
    check_bot_id(bot).ok()?;
    if !matches!(folder, "Reports" | "Inbox") || check_bot_id(name).is_err() {
        return None;
    }
    let path = vault.join("Bots").join(bot).join(folder).join(name);
    let s = std::fs::read_to_string(&path).ok()?;
    let (_, body) = split_frontmatter(&s);
    let modified = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some(Report {
        bot: bot.to_string(),
        folder: folder.to_string(),
        name: name.to_string(),
        path: path.strip_prefix(vault).unwrap_or(&path).to_string_lossy().to_string(),
        modified,
        meta: frontmatter_json(&s),
        excerpt: body.chars().take(400).collect(),
    })
}

pub fn list_reports(vault: &Path, bot: Option<&str>) -> Vec<Report> {
    let bots: Vec<String> = match bot {
        Some(b) if check_bot_id(b).is_ok() => vec![b.to_string()],
        Some(_) => vec![],
        None => list_bots(vault).into_iter().map(|b| b.id).collect(),
    };
    let mut out = vec![];
    for b in bots {
        for folder in ["Reports", "Inbox"] {
            if let Ok(rd) = std::fs::read_dir(vault.join("Bots").join(&b).join(folder)) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.ends_with(".md") {
                        if let Some(r) = read_report(vault, &b, folder, &n) {
                            out.push(r);
                        }
                    }
                }
            }
        }
    }
    out.sort_by_key(|r| -r.modified);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("hive-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn frontmatter_roundtrip() {
        let (fm, body) = split_frontmatter("---\nname: X\ncolor: \"#fff\"\n---\nHello\n");
        assert_eq!(fm, Some("name: X\ncolor: \"#fff\""));
        assert_eq!(body, "Hello\n");
        assert_eq!(split_frontmatter("no fm").0, None);
    }

    #[test]
    fn init_vault_creates_starter_team_with_memory_import() {
        let v = tmp();
        init_vault(&v, &["Orchestrator".into(), "Coder".into()]).unwrap();
        let bots = list_bots(&v);
        assert_eq!(bots.len(), 2);
        assert_eq!(bots[0].id, "Orchestrator"); // orchestrator sorts first
        assert!(bots[0].profile.orchestrator);
        let claude = std::fs::read_to_string(v.join("Bots/Coder/CLAUDE.md")).unwrap();
        assert!(claude.trim_end().ends_with("@MEMORY.md"));
        assert!(claude.contains(&v.join("Bots/Coder").to_string_lossy().to_string()));
        assert!(v.join("Bots/Coder/MEMORY.md").exists());
        assert!(v.join(".ghostteam/sessions").is_dir());
        std::fs::remove_dir_all(v).ok();
    }

    #[test]
    fn archive_bot_moves_the_folder_and_keeps_it() {
        let v = tmp();
        init_vault(&v, &["Orchestrator".into(), "Coder".into()]).unwrap();
        std::fs::write(v.join("Bots/Coder/MEMORY.md"), "remember me").unwrap();
        assert_eq!(archive_bot(&v, "Coder").unwrap(), "Archive/Bots/Coder");
        assert!(!v.join("Bots/Coder").exists());
        assert_eq!(std::fs::read_to_string(v.join("Archive/Bots/Coder/MEMORY.md")).unwrap(), "remember me");
        assert_eq!(list_bots(&v).len(), 1);
        // a second bot with the same name archived later doesn't overwrite the first
        init_vault(&v, &["Coder".into()]).unwrap();
        assert!(archive_bot(&v, "Coder").unwrap().starts_with("Archive/Bots/Coder "));
        assert!(archive_bot(&v, "../x").is_err());
        std::fs::remove_dir_all(v).ok();
    }

    #[test]
    fn display_names_must_not_clash() {
        let v = tmp();
        init_vault(&v, &["Orchestrator".into(), "Coder".into(), "Reviewer".into()]).unwrap();
        assert!(check_name_free(&v, "Pixel", Some("Coder")).is_ok());
        assert!(check_name_free(&v, "coder", Some("Coder")).is_ok()); // its own name is fine
        assert!(check_name_free(&v, "reviewer", Some("Coder")).is_err()); // another bot's folder
        let mut b = read_bot(&v, "Reviewer").unwrap();
        b.profile.name = "Hawk".into();
        std::fs::write(v.join("Bots/Reviewer/Bot.md"), render_bot_md(&b.profile, &b.description)).unwrap();
        assert_eq!(read_bot(&v, "Reviewer").unwrap().profile.name, "Hawk"); // folder unchanged
        assert!(check_name_free(&v, "HAWK", Some("Coder")).is_err()); // another bot's display name
        assert!(check_name_free(&v, "Hawk", None).is_err());
        std::fs::remove_dir_all(v).ok();
    }

    #[test]
    fn profile_render_preserves_unknown_fields() {
        let v = tmp();
        let dir = v.join("Bots/Z");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Bot.md"), "---\nname: Z\nrole: r\navatar: \"🤖\"\ncolor: \"#000\"\ncustom_flag: 7\n---\nDesc").unwrap();
        let b = read_bot(&v, "Z").unwrap();
        let out = render_bot_md(&b.profile, &b.description);
        assert!(out.contains("custom_flag: 7"));
        assert!(out.contains("type: bot"));
        std::fs::remove_dir_all(v).ok();
    }

    #[test]
    fn teams_create_list_delete_keeps_memory() {
        let v = std::env::temp_dir().join(format!("hive-teams-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&v);
        std::fs::create_dir_all(&v).unwrap();
        let a = create_team(&v, "Acme Corp").unwrap();
        let b = create_team(&v, "Personal").unwrap();
        assert_eq!((a.id.as_str(), b.order > a.order), ("Acme Corp", true));
        assert!(create_team(&v, "Acme Corp").is_err());
        assert!(create_team(&v, "../x").map(|t| t.id == "x").unwrap_or(true)); // no path tricks: slashes and dots are dropped
        std::fs::write(Path::new(&a.dir).join("MEMORY.md"), "we sell anvils").unwrap();
        save_team(&v, "Acme Corp", "Acme", 9).unwrap();
        assert_eq!(list_teams(&v).last().map(|t| t.name.as_str()), Some("Acme"));
        delete_team(&v, "Acme Corp").unwrap();
        assert!(list_teams(&v).iter().all(|t| t.id != "Acme Corp"));
        // re-creating brings the memory back
        create_team(&v, "Acme Corp").unwrap();
        assert_eq!(std::fs::read_to_string(v.join("Teams/Acme Corp/MEMORY.md")).unwrap(), "we sell anvils");
        let _ = std::fs::remove_dir_all(&v);
    }

    #[test]
    fn safe_join_rejects_escapes() {
        // works on every OS: a root-only path is absolute on Unix, and a RootDir component on Windows
        let root = Path::new("/vault");
        assert!(safe_join(root, "../etc/passwd").is_err());
        assert!(safe_join(root, "../x").is_err());
        assert!(safe_join(root, "a/../../x").is_err());
        assert!(safe_join(root, "a/..").is_err());
        assert!(safe_join(root, "/etc/passwd").is_err());
        assert_eq!(safe_join(root, "Bots/X/MEMORY.md").unwrap(), root.join("Bots").join("X").join("MEMORY.md"));
        assert_eq!(safe_join(root, "./Files/a.pdf").unwrap(), root.join("Files").join("a.pdf"));
    }

    #[cfg(unix)]
    #[test]
    fn safe_join_absolute_paths_must_stay_inside() {
        let root = Path::new("/vault");
        assert!(safe_join(root, "/vault/../etc/passwd").is_err());
        assert!(safe_join(root, "/vault/Bots/../../etc").is_err());
        assert!(safe_join(root, "/vaultx/a").is_err()); // component-wise prefix, not a string prefix
        assert_eq!(safe_join(root, "/vault/Bots/X/MEMORY.md").unwrap(), PathBuf::from("/vault/Bots/X/MEMORY.md"));
        assert_eq!(safe_join(root, "/vault").unwrap(), PathBuf::from("/vault"));
    }

    #[cfg(windows)]
    #[test]
    fn safe_join_rejects_windows_roots_and_drives() {
        let root = Path::new(r"C:\vault");
        assert!(safe_join(root, r"\x").is_err());
        assert!(safe_join(root, r"C:\x").is_err());
        assert!(safe_join(root, r"C:x").is_err());
        assert!(safe_join(root, r"D:\vault\x").is_err());
        assert!(safe_join(root, r"C:\vault\..\x").is_err());
        assert!(safe_join(root, r"a\..\..\x").is_err());
        assert_eq!(safe_join(root, r"C:\vault\Bots\X").unwrap(), root.join("Bots").join("X"));
        assert_eq!(safe_join(root, r"Bots\X").unwrap(), root.join("Bots").join("X"));
    }

    #[test]
    fn bot_ids_cannot_escape_bots_folder() {
        for bad in ["", ".", "..", "../x", "a/b", "/etc", r"a\b", "C:", "C:x"] {
            assert!(check_bot_id(bad).is_err(), "{bad:?} should be refused");
        }
        for ok in ["Coder", "My Bot", "Dr. Who", "bot_2-x"] {
            assert!(check_bot_id(ok).is_ok(), "{ok:?} should be accepted");
        }
        let v = tmp();
        assert!(read_bot(&v, "../../etc").is_err());
        assert!(read_bot(&v, "/etc").is_err());
        assert!(read_report(&v, "../x", "Reports", "a.md").is_none());
        assert!(read_report(&v, "X", "../..", "a.md").is_none());
        assert!(list_reports(&v, Some("/etc")).is_empty());
        std::fs::remove_dir_all(v).ok();
    }
}
