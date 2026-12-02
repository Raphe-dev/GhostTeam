//! Who changed each uncommitted file: a GhostTeam bot, another Claude Code session, or someone/something else.
//!
//! Read-only. It looks through Claude Code transcripts (`~/.claude/projects/**/*.jsonl`) for Edit/Write
//! tool calls on the file (and shell commands that name it) made since the file was last committed.
//! Edits by sessions GhostTeam started are credited to that bot. A file nobody touched through Claude, or
//! one changed again well after the last Claude edit, gets a "manual" entry.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Actor {
    /// "bot" | "claude" | "manual"
    pub kind: String,
    pub bot: Option<String>,
    pub session: Option<String>,
    /// folder the other Claude session ran in
    pub cwd: Option<String>,
    pub edits: u32,
    /// ms since epoch of the latest change
    pub last: i64,
    /// true when only seen in a shell command (sed, a script…), not an edit tool
    pub shell: bool,
}

#[derive(Clone, Debug)]
struct Ev {
    session: String,
    cwd: String,
    ts: i64,
    /// absolute path for edit tools
    file: Option<String>,
    /// shell command text for Bash
    command: Option<String>,
}

const EDIT_TOOLS: &[&str] = &["Edit", "Write", "MultiEdit", "NotebookEdit"];
/// a file modified this long after the last Claude edit was changed again by something else
const LATER_MS: i64 = 15_000;

type Cache = HashMap<(PathBuf, String), (SystemTime, u64, Vec<Ev>)>;
static CACHE: parking_lot::Mutex<Option<Cache>> = parking_lot::Mutex::new(None);

fn ts_of(v: &serde_json::Value) -> i64 {
    v["timestamp"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|d| d.timestamp_millis()).unwrap_or(0)
}

/// Edit and shell events in one transcript that mention `root`. The time used is the tool result's
/// (when the change actually happened), falling back to the call's.
fn scan(path: &Path, root: &str) -> Vec<Ev> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let mut pending: HashMap<String, Ev> = HashMap::new();
    let mut out = vec![];
    for line in text.lines() {
        if !line.contains(root) && !line.contains("tool_result") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let Some(content) = v["message"]["content"].as_array() else { continue };
        for c in content {
            match c["type"].as_str() {
                Some("tool_use") => {
                    let name = c["name"].as_str().unwrap_or("");
                    let id = c["id"].as_str().unwrap_or("").to_string();
                    let input = &c["input"];
                    let base = Ev {
                        session: v["sessionId"].as_str().unwrap_or("").to_string(),
                        cwd: v["cwd"].as_str().unwrap_or("").to_string(),
                        ts: ts_of(&v),
                        file: None,
                        command: None,
                    };
                    if EDIT_TOOLS.contains(&name) {
                        let f = input["file_path"].as_str().or(input["notebook_path"].as_str()).unwrap_or("");
                        if f.starts_with(root) {
                            pending.insert(id, Ev { file: Some(f.to_string()), ..base });
                        }
                    } else if name == "Bash" {
                        let cmd = input["command"].as_str().unwrap_or("");
                        if cmd.contains(root) || base.cwd.starts_with(root) {
                            pending.insert(id, Ev { command: Some(cmd.chars().take(4000).collect()), ..base });
                        }
                    }
                }
                Some("tool_result") => {
                    if let Some(mut e) = c["tool_use_id"].as_str().and_then(|id| pending.remove(id)) {
                        if c["is_error"].as_bool() == Some(true) {
                            continue;
                        }
                        let t = ts_of(&v);
                        if t > 0 {
                            e.ts = t;
                        }
                        out.push(e);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Events for `root` from every transcript modified at or after `since` (ms).
fn events(projects: &Path, root: &str, since: i64) -> Vec<Ev> {
    let since_t = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(since.max(0) as u64);
    let mut guard = CACHE.lock();
    let cache = guard.get_or_insert_with(HashMap::new);
    let mut out = vec![];
    for entry in walkdir::WalkDir::new(projects).max_depth(4).into_iter().filter_map(Result::ok) {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(m) = entry.metadata() else { continue };
        let Ok(mt) = m.modified() else { continue };
        if mt < since_t {
            continue;
        }
        let key = (p.to_path_buf(), root.to_string());
        let fresh = matches!(cache.get(&key), Some((t, len, _)) if *t == mt && *len == m.len());
        if !fresh {
            cache.insert(key.clone(), (mt, m.len(), scan(p, root)));
        }
        out.extend(cache[&key].2.iter().filter(|e| e.ts >= since).cloned());
    }
    out
}

/// Shell commands that can change files (a grep or cat that names a file doesn't count).
fn may_write(cmd: &str) -> bool {
    const W: &[&str] = &[">", "sed -i", "perl -i", "python", "node ", "ruby ", "deno ", "bun ", "tee ", "mv ", "cp ", "rm ", "touch ", "patch", "git apply",
        "git checkout", "git restore", "git mv", "prettier", "--fix", "--write", "fmt", "codemod", "npx ", "swiftformat", "gofmt", "rustfmt", "black "];
    W.iter().any(|w| cmd.contains(w))
}

/// Does a shell command plausibly touch `rel` (relative to the repo root)?
fn command_names(cmd: &str, root: &str, rel: &str) -> bool {
    if !may_write(cmd) {
        return false;
    }
    if cmd.contains(&format!("{root}/{rel}")) {
        return true;
    }
    // scripts often cd into a subfolder first: match the last two path components (dir/file.ext)
    let parts: Vec<&str> = rel.split('/').collect();
    let tail = if parts.len() >= 2 { parts[parts.len() - 2..].join("/") } else { return false };
    cmd.contains(&tail)
}

/// Attribute `files` (paths relative to `root`). `since` gives, per file, when it was last committed (ms, 0 if never).
pub fn attribute(projects: &Path, root: &str, files: &[(String, i64, Option<i64>)], bots: &HashMap<String, String>) -> HashMap<String, Vec<Actor>> {
    let min_since = files.iter().map(|f| f.1).min().unwrap_or(0);
    let evs = events(projects, root, min_since);
    let mut out = HashMap::new();
    for (rel, since, mtime) in files {
        let abs = format!("{root}/{rel}");
        let mut by: HashMap<String, Actor> = HashMap::new();
        for e in evs.iter().filter(|e| e.ts >= *since) {
            let (hit, shell) = match (&e.file, &e.command) {
                (Some(f), _) => (*f == abs, false),
                (_, Some(c)) => (command_names(c, root, rel), true),
                _ => (false, false),
            };
            if !hit {
                continue;
            }
            let bot = bots.get(&e.session).cloned();
            let a = by.entry(e.session.clone()).or_insert_with(|| Actor {
                kind: if bot.is_some() { "bot" } else { "claude" }.into(),
                bot,
                session: Some(e.session.clone()),
                cwd: Some(e.cwd.clone()).filter(|c| !c.is_empty()),
                edits: 0,
                last: 0,
                shell: true,
            });
            a.edits += 1;
            a.last = a.last.max(e.ts);
            a.shell &= shell;
        }
        let mut actors: Vec<Actor> = by.into_values().collect();
        actors.sort_by(|a, b| b.last.cmp(&a.last));
        let last_claude = actors.iter().map(|a| a.last).max();
        let changed_later = matches!((mtime, last_claude), (Some(m), Some(l)) if *m > l + LATER_MS);
        if actors.is_empty() || changed_later {
            actors.insert(0, Actor { kind: "manual".into(), bot: None, session: None, cwd: None, edits: 0, last: mtime.unwrap_or(0), shell: false });
        }
        out.insert(rel.clone(), actors);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // reads real transcripts: ATTR_ROOT=/path/to/repo cargo test real_attribution -- --ignored --nocapture
    fn real_attribution() {
        let root = std::env::var("ATTR_ROOT").unwrap();
        let files: Vec<(String, i64, Option<i64>)> = std::env::var("ATTR_FILES").unwrap().split(',').map(|f| {
            let m = std::fs::metadata(format!("{root}/{f}")).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
            (f.to_string(), 0, m)
        }).collect();
        let t = std::time::Instant::now();
        let got = attribute(&crate::session::projects_dir(), &root, &files, &HashMap::new());
        println!("first scan {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let _ = attribute(&crate::session::projects_dir(), &root, &files, &HashMap::new());
        println!("cached scan {:?}", t.elapsed());
        for (f, a) in got {
            println!("{f}: {:?}", a.iter().map(|a| format!("{}{} x{}{}", a.kind, a.bot.as_ref().map(|b| format!("({b})")).unwrap_or_default(), a.edits, if a.shell { " shell" } else { "" })).collect::<Vec<_>>());
        }
    }

    #[test]
    fn credits_bots_other_sessions_and_hands() {
        let dir = std::env::temp_dir().join(format!("hive-attr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let proj = dir.join("projects/-repo");
        std::fs::create_dir_all(&proj).unwrap();
        let root = "/repo";
        let line = |sid: &str, ts: &str, content: serde_json::Value| serde_json::json!({ "sessionId": sid, "cwd": "/repo", "timestamp": ts, "message": { "content": content } }).to_string();
        let use_ = |id: &str, name: &str, input: serde_json::Value| serde_json::json!([{ "type": "tool_use", "id": id, "name": name, "input": input }]);
        let res = |id: &str| serde_json::json!([{ "type": "tool_result", "tool_use_id": id, "content": "ok" }]);
        let bot = [
            line("s-bot", "2026-12-01T10:00:00Z", use_("1", "Edit", serde_json::json!({ "file_path": "/repo/src/a.ts" }))),
            line("s-bot", "2026-12-01T10:00:02Z", res("1")),
            line("s-bot", "2026-12-01T10:05:00Z", use_("2", "Write", serde_json::json!({ "file_path": "/repo/src/b.ts" }))),
            line("s-bot", "2026-12-01T10:05:01Z", serde_json::json!([{ "type": "tool_result", "tool_use_id": "2", "content": "denied", "is_error": true }])),
        ]
        .join("\n");
        let other = [
            line("s-cli", "2026-12-01T11:00:00Z", use_("9", "Bash", serde_json::json!({ "command": "cd /repo/lib && sed -i '' 's/x/y/' util/c.rs" }))),
            line("s-cli", "2026-12-01T11:00:01Z", res("9")),
            line("s-cli", "2026-12-01T11:30:00Z", use_("10", "Bash", serde_json::json!({ "command": "grep -n x /repo/src/a.ts" }))),
            line("s-cli", "2026-12-01T11:30:01Z", res("10")),
        ]
        .join("\n");
        std::fs::write(proj.join("s-bot.jsonl"), bot).unwrap();
        std::fs::write(proj.join("s-cli.jsonl"), other).unwrap();
        let bots = HashMap::from([("s-bot".to_string(), "Coder".to_string())]);
        let t = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp_millis();
        let files = vec![
            ("src/a.ts".to_string(), 0, Some(t("2026-12-01T10:00:02Z"))),
            ("src/b.ts".to_string(), 0, Some(t("2026-12-01T10:06:00Z"))),     // the write failed: by hand
            ("lib/util/c.rs".to_string(), 0, Some(t("2026-12-01T11:00:01Z"))), // shell, other session
            ("src/a2.ts".to_string(), t("2026-12-02T00:00:00Z"), None),         // committed after the edits
        ];
        let got = attribute(&dir.join("projects"), root, &files, &bots);
        assert_eq!(got["src/a.ts"].len(), 1);
        assert_eq!(got["src/a.ts"][0].kind, "bot");
        assert_eq!(got["src/a.ts"][0].bot.as_deref(), Some("Coder"));
        assert_eq!(got["src/b.ts"][0].kind, "manual");
        assert_eq!(got["lib/util/c.rs"][0].kind, "claude");
        assert!(got["lib/util/c.rs"][0].shell);
        assert_eq!(got["src/a2.ts"][0].kind, "manual");
        // edited by the bot, then changed a minute later by something else
        let later = attribute(&dir.join("projects"), root, &[("src/a.ts".to_string(), 0, Some(t("2026-12-01T10:01:30Z")))], &bots);
        assert_eq!(later["src/a.ts"].iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["manual", "bot"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
