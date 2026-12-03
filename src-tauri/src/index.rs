//! Claude Code Manager: indexes ~/.claude/projects/**/*.jsonl (read-only, PLAN §3.6).
//! Incremental: only files whose size or mtime changed are re-parsed. Cache lives in app data.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;


#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Tok {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}
impl Tok {
    fn add(&mut self, o: &Tok) {
        self.input += o.input;
        self.output += o.output;
        self.cache_read += o.cache_read;
        self.cache_write += o.cache_write;
    }
}

/// Lines added / removed (from Claude Code's own patches).
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Lines {
    pub added: u64,
    pub removed: u64,
}
impl Lines {
    fn add(&mut self, o: &Lines) {
        self.added += o.added;
        self.removed += o.removed;
    }
}

/// What the session did to code: exact line counts from `structuredPatch`, commands from Bash calls.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Code {
    pub lines: Lines,
    /// successful Edit / Write / MultiEdit / NotebookEdit calls
    pub edits: u32,
    /// edits that Claude Code rejected (string not found, file changed…)
    pub edit_errors: u32,
    pub files_created: u32,
    /// file extension ("ts", "rs"…) → lines
    pub by_ext: BTreeMap<String, Lines>,
    /// date (YYYY-MM-DD, local) → lines
    pub days: BTreeMap<String, Lines>,
    /// file → number of edits (capped)
    pub file_edits: BTreeMap<String, u32>,
    pub commands: u32,
    pub command_errors: u32,
    pub tests: u32,
    pub test_errors: u32,
    pub builds: u32,
    pub build_errors: u32,
    pub commits: u32,
    pub pushes: u32,
    pub prs: u32,
    /// Read / Grep / Glob calls: how much the model looked before it changed things
    pub reads: u32,
}
impl Code {
    fn merge(&mut self, o: &Code) {
        self.lines.add(&o.lines);
        self.edits += o.edits;
        self.edit_errors += o.edit_errors;
        self.files_created += o.files_created;
        for (k, v) in &o.by_ext {
            self.by_ext.entry(k.clone()).or_default().add(v);
        }
        for (k, v) in &o.days {
            self.days.entry(k.clone()).or_default().add(v);
        }
        for (k, v) in &o.file_edits {
            if self.file_edits.len() < 300 || self.file_edits.contains_key(k) {
                *self.file_edits.entry(k.clone()).or_default() += v;
            }
        }
        self.commands += o.commands;
        self.command_errors += o.command_errors;
        self.tests += o.tests;
        self.test_errors += o.test_errors;
        self.builds += o.builds;
        self.build_errors += o.build_errors;
        self.commits += o.commits;
        self.pushes += o.pushes;
        self.prs += o.prs;
        self.reads += o.reads;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Edit,
    Command { test: bool, build: bool },
    Other,
}

/// Rough command classification: is this Bash call running tests, or a build / type check?
fn classify(cmd: &str) -> (bool, bool) {
    let c = cmd.to_lowercase();
    const TEST: &[&str] = &[
        "pytest", "jest", "vitest", "cargo test", "cargo nextest", "go test", "npm test", "npm run test", "pnpm test", "pnpm run test", "yarn test",
        "bun test", "rspec", "mocha", "phpunit", "unittest", "playwright test", "swift test", "xcodebuild test", "mix test", "dotnet test",
    ];
    const BUILD: &[&str] = &[
        "cargo build", "cargo check", "cargo clippy", "npm run build", "pnpm build", "pnpm run build", "yarn build", "vite build", "tsc", "vue-tsc",
        "go build", "xcodebuild", "gradle", "make", "swift build", "dotnet build", "next build", "eslint", "npm run lint", "ruff", "mypy",
    ];
    let word = |pat: &str| {
        c.match_indices(pat).any(|(i, _)| {
            let before = c[..i].chars().last().map(|ch| !ch.is_alphanumeric() && ch != '-' && ch != '_').unwrap_or(true);
            let after = c[i + pat.len()..].chars().next().map(|ch| !ch.is_alphanumeric() && ch != '-' && ch != '_').unwrap_or(true);
            before && after
        })
    };
    let test = TEST.iter().any(|p| word(p));
    let build = !test && BUILD.iter().any(|p| word(p));
    (test, build)
}

fn ext_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() && e.len() <= 10 => e.to_lowercase(),
        _ => name.to_lowercase(), // Makefile, Dockerfile…
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct FileSummary {
    pub cwd: Option<String>,
    pub first_ts: Option<String>,
    pub last_ts: Option<String>,
    pub first_prompt: Option<String>,
    pub title: Option<String>,
    pub branch: Option<String>,
    pub version: Option<String>,
    pub cost_usd: Option<f64>,
    pub user_msgs: u32,
    pub assistant_msgs: u32,
    pub tokens: Tok,
    pub by_model: BTreeMap<String, Tok>,
    pub tools: BTreeMap<String, u32>,
    pub files: Vec<String>,
    /// date (YYYY-MM-DD, local) → model → tokens
    pub days: BTreeMap<String, BTreeMap<String, Tok>>,
    pub hours: BTreeMap<u8, u32>,
    #[serde(default)]
    pub code: Code,
    /// 5-minute slots (minutes since epoch / 5) with activity; gaps up to IDLE between records are filled
    #[serde(default)]
    pub active_slots: Vec<u32>,
    /// time Claude spent on prompts: gaps between records inside a turn (each capped by IDLE), excluding your think time
    #[serde(default)]
    pub busy_ms: u64,
}

/// A gap longer than this between two records means nobody was working.
const IDLE_MS: i64 = 10 * 60_000;
const SLOT_MS: i64 = 5 * 60_000;

#[derive(Serialize, Deserialize, Clone)]
struct Cached {
    size: u64,
    mtime: i64,
    summary: FileSummary,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SessionSummary {
    pub id: String,
    pub path: String,
    pub project: String,
    pub project_dir: String,
    pub size: u64,
    pub subagents: u32,
    pub bot: Option<String>,
    /// "yes" = a full copy is in the vault archive, "stale" = archived but the session grew since
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<String>,
    /// Claude Code has deleted the transcript; only the metrics GhostTeam kept remain
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    #[serde(flatten)]
    pub s: FileSummary,
}

/// Metrics outlive Claude Code's own cleanup (cleanupPeriodDays, 30 by default): every session GhostTeam has
/// indexed is kept in a small ledger, without the conversation itself. Sessions whose transcript is gone are
/// returned with `gone: true`, so 90-day and all-time stats keep counting them.
#[derive(Serialize, Deserialize, Default)]
struct Ledger {
    version: u32,
    sessions: HashMap<String, SessionSummary>,
}

fn load_ledger(path: &Path) -> Ledger {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_ledger(path: &Path, l: &Ledger) {
    let Ok(json) = serde_json::to_string(l) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // write then rename, so a crash never leaves a half-written ledger
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Keeps the ledger in step with the live sessions and appends the sessions Claude Code has deleted.
pub fn with_ledger(mut live: Vec<SessionSummary>, ledger_path: &Path) -> Vec<SessionSummary> {
    let mut l = load_ledger(ledger_path);
    let mut changed = l.version != 1;
    l.version = 1;
    let live_ids: std::collections::HashSet<String> = live.iter().map(|s| s.id.clone()).collect();
    for s in &live {
        let fresh = l.sessions.get(&s.id).map(|o| o.size != s.size || o.s.last_ts != s.s.last_ts || o.subagents != s.subagents || o.bot != s.bot || o.gone != s.gone || o.path != s.path).unwrap_or(true);
        if fresh {
            let mut keep = s.clone();
            keep.s.files.clear(); // the edited-files list is already in code.file_edits
            l.sessions.insert(s.id.clone(), keep);
            changed = true;
        }
    }
    for (id, s) in l.sessions.iter_mut() {
        if !live_ids.contains(id) {
            // neither Claude Code nor the archive has it any more: metrics only
            if !s.gone || s.archived.is_some() {
                s.gone = true;
                s.archived = None;
                changed = true;
            }
            live.push(s.clone());
        }
    }
    if changed {
        save_ledger(ledger_path, &l);
    }
    live.sort_by(|a, b| b.s.last_ts.cmp(&a.s.last_ts));
    live
}

static CACHE: Mutex<Option<HashMap<String, Cached>>> = Mutex::new(None);

fn cache_file() -> PathBuf {
    crate::state::data_dir().join("cc-index-v3.json")
}

fn short_text(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| if b["type"] == "text" { b["text"].as_str().map(|s| s.to_string()) } else { None }).collect::<Vec<_>>().join(" "),
        _ => return None,
    };
    let t = s.trim();
    if t.is_empty() || t.starts_with('<') || t.starts_with("Caveat:") || t.starts_with("[Request interrupted") {
        return None;
    }
    Some(t.chars().take(240).collect())
}

pub fn summarize(path: &Path) -> FileSummary {
    let mut s = FileSummary::default();
    let Ok(content) = std::fs::read_to_string(path) else { return s };
    let mut seen_msg: std::collections::HashSet<String> = Default::default();
    let mut pending: HashMap<String, Kind> = HashMap::new();
    let mut slots: std::collections::BTreeSet<u32> = Default::default();
    let mut last_ms: Option<i64> = None;
    for line in content.lines() {
        // cheap pre-filter: skip big records we don't need
        if !(line.contains("\"assistant\"") || line.contains("\"user\"") || line.contains("ai-title") || line.contains("cost-state") || line.contains("custom-title")) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let ty = v["type"].as_str().unwrap_or("");
        match ty {
            "ai-title" => s.title = v["aiTitle"].as_str().map(|x| x.to_string()).or(s.title.take()),
            "custom-title" => s.title = v["customTitle"].as_str().or(v["title"].as_str()).map(|x| x.to_string()).or(s.title.take()),
            "cost-state" => s.cost_usd = v["totalCostUSD"].as_f64().or(s.cost_usd),
            "user" | "assistant" => {
                if let Some(t) = v["timestamp"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|d| d.timestamp_millis()) {
                    let is_prompt = ty == "user"
                        && !v["isMeta"].as_bool().unwrap_or(false)
                        && v["message"]["content"].as_array().map(|a| !a.iter().any(|b| b["type"] == "tool_result")).unwrap_or(true)
                        && short_text(&v["message"]["content"]).is_some();
                    if let Some(p) = last_ms {
                        let gap = t - p;
                        if (0..=IDLE_MS).contains(&gap) {
                            let mut x = p;
                            while x < t {
                                slots.insert((x / SLOT_MS) as u32);
                                x += SLOT_MS;
                            }
                            if !is_prompt {
                                s.busy_ms += gap as u64;
                            }
                        }
                    }
                    slots.insert((t / SLOT_MS) as u32);
                    if last_ms.map(|p| t >= p).unwrap_or(true) {
                        last_ms = Some(t);
                    }
                }
                if let Some(ts) = v["timestamp"].as_str() {
                    if s.first_ts.is_none() {
                        s.first_ts = Some(ts.to_string());
                    }
                    s.last_ts = Some(ts.to_string());
                }
                if s.cwd.is_none() {
                    s.cwd = v["cwd"].as_str().map(|x| x.to_string());
                }
                if s.branch.is_none() {
                    s.branch = v["gitBranch"].as_str().filter(|b| *b != "HEAD").map(|x| x.to_string());
                }
                if let Some(ver) = v["version"].as_str() {
                    s.version = Some(ver.to_string());
                }
                let local = v["timestamp"]
                    .as_str()
                    .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                    .map(|d| d.with_timezone(&chrono::Local));
                if ty == "user" {
                    code_from_results(&v, &mut pending, &mut s.code, local.map(|d| d.format("%Y-%m-%d").to_string()));
                    let human = !v["isMeta"].as_bool().unwrap_or(false)
                        && v["message"]["content"].as_array().map(|a| !a.iter().any(|b| b["type"] == "tool_result")).unwrap_or(true);
                    if human {
                        if let Some(t) = short_text(&v["message"]["content"]) {
                            s.user_msgs += 1;
                            if s.first_prompt.is_none() {
                                s.first_prompt = Some(t);
                            }
                            if let Some(d) = local {
                                use chrono::Timelike;
                                *s.hours.entry(d.hour() as u8).or_default() += 1;
                            }
                        }
                    }
                } else {
                    let msg = &v["message"];
                    let model = msg["model"].as_str().unwrap_or("unknown").to_string();
                    if model == "<synthetic>" {
                        continue;
                    }
                    if let Some(content) = msg["content"].as_array() {
                        for b in content {
                            if b["type"] == "tool_use" {
                                let name = b["name"].as_str().unwrap_or("?").to_string();
                                if matches!(name.as_str(), "Edit" | "Write" | "MultiEdit" | "NotebookEdit") {
                                    if let Some(fp) = b["input"]["file_path"].as_str() {
                                        if !s.files.iter().any(|f| f == fp) && s.files.len() < 200 {
                                            s.files.push(fp.to_string());
                                        }
                                    }
                                }
                                let id = b["id"].as_str().unwrap_or("").to_string();
                                let kind = match name.as_str() {
                                    "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => Kind::Edit,
                                    "Bash" => {
                                        let cmd = b["input"]["command"].as_str().unwrap_or("");
                                        let lc = cmd.to_lowercase();
                                        if lc.contains("git commit") { s.code.commits += 1; }
                                        if lc.contains("git push") { s.code.pushes += 1; }
                                        if lc.contains("gh pr create") { s.code.prs += 1; }
                                        let (test, build) = classify(cmd);
                                        Kind::Command { test, build }
                                    }
                                    "Read" | "Grep" | "Glob" => {
                                        s.code.reads += 1;
                                        Kind::Other
                                    }
                                    _ => Kind::Other,
                                };
                                if !id.is_empty() && kind != Kind::Other {
                                    pending.insert(id, kind);
                                }
                                *s.tools.entry(name).or_default() += 1;
                            }
                        }
                    }
                    // usage is repeated on every content block of a message: count each message id once
                    let mid = msg["id"].as_str().unwrap_or("").to_string();
                    if !mid.is_empty() && !seen_msg.insert(mid) {
                        continue;
                    }
                    s.assistant_msgs += 1;
                    let u = &msg["usage"];
                    let t = Tok {
                        input: u["input_tokens"].as_u64().unwrap_or(0),
                        output: u["output_tokens"].as_u64().unwrap_or(0),
                        cache_read: u["cache_read_input_tokens"].as_u64().unwrap_or(0),
                        cache_write: u["cache_creation_input_tokens"].as_u64().unwrap_or(0),
                    };
                    s.tokens.add(&t);
                    s.by_model.entry(model.clone()).or_default().add(&t);
                    if let Some(d) = local {
                        s.days.entry(d.format("%Y-%m-%d").to_string()).or_default().entry(model).or_default().add(&t);
                    }
                }
            }
            _ => {}
        }
    }
    s.active_slots = slots.into_iter().collect();
    s
}

/// A user record carrying tool results: count edit lines from Claude Code's patch, and command outcomes.
fn code_from_results(v: &Value, pending: &mut HashMap<String, Kind>, code: &mut Code, day: Option<String>) {
    let Some(blocks) = v["message"]["content"].as_array() else { return };
    for b in blocks.iter().filter(|b| b["type"] == "tool_result") {
        let Some(kind) = b["tool_use_id"].as_str().and_then(|id| pending.remove(id)) else { continue };
        let failed = b["is_error"].as_bool().unwrap_or(false);
        match kind {
            Kind::Edit if failed => code.edit_errors += 1,
            Kind::Edit => {
                code.edits += 1;
                let r = &v["toolUseResult"];
                let path = r["filePath"].as_str().unwrap_or("");
                let mut l = Lines::default();
                if let Some(hunks) = r["structuredPatch"].as_array().filter(|h| !h.is_empty()) {
                    for line in hunks.iter().filter_map(|h| h["lines"].as_array()).flatten().filter_map(|x| x.as_str()) {
                        if line.starts_with('+') {
                            l.added += 1;
                        } else if line.starts_with('-') {
                            l.removed += 1;
                        }
                    }
                } else if r["type"] == "create" {
                    code.files_created += 1;
                    l.added = r["content"].as_str().map(|c| c.lines().count() as u64).unwrap_or(0);
                }
                code.lines.add(&l);
                if !path.is_empty() {
                    code.by_ext.entry(ext_of(path)).or_default().add(&l);
                    if code.file_edits.len() < 300 || code.file_edits.contains_key(path) {
                        *code.file_edits.entry(path.to_string()).or_default() += 1;
                    }
                }
                if let Some(d) = &day {
                    code.days.entry(d.clone()).or_default().add(&l);
                }
            }
            Kind::Command { test, build } => {
                code.commands += 1;
                code.command_errors += failed as u32;
                if test {
                    code.tests += 1;
                    code.test_errors += failed as u32;
                }
                if build {
                    code.builds += 1;
                    code.build_errors += failed as u32;
                }
            }
            Kind::Other => {}
        }
    }
}

fn merge(into: &mut FileSummary, o: &FileSummary) {
    into.code.merge(&o.code);
    // sub-agents run inside the parent's turn: their activity widens working time, but Claude-busy stays the parent's
    if !o.active_slots.is_empty() {
        let mut all: std::collections::BTreeSet<u32> = into.active_slots.iter().copied().collect();
        all.extend(o.active_slots.iter().copied());
        into.active_slots = all.into_iter().collect();
    }
    into.tokens.add(&o.tokens);
    for (m, t) in &o.by_model {
        into.by_model.entry(m.clone()).or_default().add(t);
    }
    for (k, n) in &o.tools {
        *into.tools.entry(k.clone()).or_default() += n;
    }
    for (d, m) in &o.days {
        let e = into.days.entry(d.clone()).or_default();
        for (model, t) in m {
            e.entry(model.clone()).or_default().add(t);
        }
    }
    into.assistant_msgs += o.assistant_msgs;
    for f in &o.files {
        if !into.files.contains(f) && into.files.len() < 200 {
            into.files.push(f.clone());
        }
    }
}

fn meta(p: &Path) -> (u64, i64) {
    std::fs::metadata(p)
        .map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)))
        .unwrap_or((0, 0))
}

/// Returns every session, re-parsing only changed files. Sessions that only survive as a copy in
/// GhostTeam's archive (Claude Code deleted the original) come back with `gone: true` and the archive path.
pub fn index(projects: &Path, bot_sessions: &HashMap<String, String>, archive: Option<&Path>) -> Vec<SessionSummary> {
    let mut guard = CACHE.lock();
    if guard.is_none() {
        *guard = Some(std::fs::read_to_string(cache_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default());
    }
    let cache = guard.as_mut().unwrap();

    // (session path, project dir name, [subagent paths], only in the archive)
    let mut sessions: Vec<(PathBuf, String, Vec<PathBuf>, bool)> = vec![];
    let mut seen_ids: std::collections::HashSet<String> = Default::default();
    let roots: Vec<(PathBuf, bool)> = std::iter::once((projects.to_path_buf(), false)).chain(archive.map(|a| (a.to_path_buf(), true))).collect();
    for (root, from_archive) in roots {
    let Ok(rd) = std::fs::read_dir(&root) else { continue };
    {
        for proj in rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()) {
            let pdir = proj.file_name().to_string_lossy().to_string();
            if let Ok(files) = std::fs::read_dir(proj.path()) {
                for f in files.filter_map(|e| e.ok()) {
                    let p = f.path();
                    if p.extension().map(|x| x == "jsonl").unwrap_or(false) {
                        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
                        // the live transcript wins over its archived copy
                        if !seen_ids.insert(stem.clone()) {
                            continue;
                        }
                        let sub_dir = proj.path().join(&stem).join("subagents");
                        let subs: Vec<PathBuf> = std::fs::read_dir(&sub_dir)
                            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "jsonl").unwrap_or(false)).collect())
                            .unwrap_or_default();
                        sessions.push((p, pdir.clone(), subs, from_archive));
                    }
                }
            }
        }
    }
    }

    let all_files: Vec<PathBuf> = sessions.iter().flat_map(|(p, _, subs, _)| std::iter::once(p.clone()).chain(subs.iter().cloned())).collect();
    let stale: Vec<(PathBuf, u64, i64)> = all_files
        .iter()
        .map(|p| {
            let (size, mtime) = meta(p);
            (p.clone(), size, mtime)
        })
        .filter(|(p, size, mtime)| cache.get(&p.to_string_lossy().to_string()).map(|c| c.size != *size || c.mtime != *mtime).unwrap_or(true))
        .collect();
    let fresh: Vec<(String, Cached)> = stale
        .par_iter()
        .map(|(p, size, mtime)| (p.to_string_lossy().to_string(), Cached { size: *size, mtime: *mtime, summary: summarize(p) }))
        .collect();
    let changed = !fresh.is_empty();
    for (k, v) in fresh {
        cache.insert(k, v);
    }
    let live: std::collections::HashSet<String> = all_files.iter().map(|p| p.to_string_lossy().to_string()).collect();
    cache.retain(|k, _| live.contains(k));
    if changed {
        let _ = std::fs::write(cache_file(), serde_json::to_string(&*cache).unwrap_or_default());
    }

    let mut out: Vec<SessionSummary> = sessions
        .iter()
        .filter_map(|(p, pdir, subs, from_archive)| {
            let key = p.to_string_lossy().to_string();
            let c = cache.get(&key)?;
            let mut s = c.summary.clone();
            for sp in subs {
                if let Some(sc) = cache.get(&sp.to_string_lossy().to_string()) {
                    merge(&mut s, &sc.summary);
                }
            }
            if s.first_ts.is_none() {
                return None; // empty / metadata-only file
            }
            let id = p.file_stem().unwrap().to_string_lossy().to_string();
            Some(SessionSummary {
                bot: bot_sessions.get(&id).cloned(),
                project: s.cwd.clone().unwrap_or_else(|| pdir.clone()),
                project_dir: pdir.clone(),
                path: key,
                size: c.size,
                subagents: subs.len() as u32,
                archived: from_archive.then(|| "yes".to_string()),
                gone: *from_archive,
                id,
                s,
            })
        })
        .collect();
    out.sort_by(|a, b| b.s.last_ts.cmp(&a.s.last_ts));
    out
}

#[derive(Serialize)]
pub struct SearchHit {
    pub path: String,
    pub id: String,
    pub snippet: String,
    pub count: u32,
}

/// Full-text search across transcripts (user + assistant text only).
pub fn search(projects: &Path, query: &str, archive: Option<&Path>) -> Vec<SearchHit> {
    let q = query.to_lowercase();
    if q.trim().len() < 2 {
        return vec![];
    }
    let mut seen: std::collections::HashSet<String> = Default::default();
    let files: Vec<PathBuf> = std::iter::once(projects.to_path_buf())
        .chain(archive.map(|a| a.to_path_buf()))
        .flat_map(|root| walkdir::WalkDir::new(root).into_iter().filter_map(|e| e.ok()))
        .filter(|e| e.path().extension().map(|x| x == "jsonl").unwrap_or(false) && !e.path().to_string_lossy().contains("/subagents/"))
        .map(|e| e.into_path())
        // live transcript first; skip its archived copy
        .filter(|p| seen.insert(p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()))
        .collect();
    let mut hits: Vec<SearchHit> = files
        .par_iter()
        .filter_map(|p| {
            let content = std::fs::read_to_string(p).ok()?;
            if !content.to_lowercase().contains(&q) {
                return None;
            }
            let mut count = 0;
            let mut snippet = String::new();
            for line in content.lines() {
                if !(line.contains("\"type\":\"user\"") || line.contains("\"type\":\"assistant\"")) || !line.to_lowercase().contains(&q) {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
                let text = match &v["message"]["content"] {
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(" "),
                    _ => String::new(),
                };
                let lower = text.to_lowercase();
                if let Some(i) = lower.find(&q) {
                    count += 1;
                    if snippet.is_empty() {
                        let chars: Vec<char> = text.chars().collect();
                        let ci = lower[..i].chars().count();
                        let start = ci.saturating_sub(80);
                        let end = (ci + q.chars().count() + 120).min(chars.len());
                        snippet = chars[start..end].iter().collect::<String>().replace('\n', " ");
                    }
                }
            }
            if count == 0 {
                return None;
            }
            Some(SearchHit { path: p.to_string_lossy().to_string(), id: p.file_stem()?.to_string_lossy().to_string(), snippet, count })
        })
        .collect();
    hits.sort_by(|a, b| b.count.cmp(&a.count));
    hits.truncate(200);
    hits
}

pub fn cleanup_period_days(profile: &Path) -> u32 {
    let p = profile.join("settings.json");
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["cleanupPeriodDays"].as_u64())
        .map(|n| n as u32)
        .unwrap_or(30)
}

/// Converts a transcript into readable Markdown (for "Export to vault").
pub fn to_markdown(path: &Path, title: &str) -> String {
    let mut out = format!("---\ntype: session\nsource: \"{}\"\nexported: {}\n---\n# {}\n\n", path.display(), chrono::Local::now().format("%Y-%m-%d %H:%M"), title);
    for line in crate::session::read_lines(path) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let ty = v["type"].as_str().unwrap_or("");
        if ty != "user" && ty != "assistant" || v["isSidechain"].as_bool().unwrap_or(false) {
            continue;
        }
        match &v["message"]["content"] {
            Value::String(s) if ty == "user" && !s.starts_with('<') => out.push_str(&format!("## 🧑 You\n\n{s}\n\n")),
            Value::Array(a) => {
                for b in a {
                    match b["type"].as_str().unwrap_or("") {
                        "text" if ty == "assistant" => out.push_str(&format!("{}\n\n", b["text"].as_str().unwrap_or(""))),
                        "text" if !b["text"].as_str().unwrap_or("").starts_with('<') => out.push_str(&format!("## 🧑 You\n\n{}\n\n", b["text"].as_str().unwrap_or(""))),
                        "tool_use" => out.push_str(&format!(
                            "> 🔧 **{}** `{}`\n\n",
                            b["name"].as_str().unwrap_or(""),
                            crate::hooks::tool_summary(b["name"].as_str().unwrap_or(""), &b["input"]).unwrap_or_default().replace('`', "'")
                        )),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarizes_fixture_and_dedupes_usage_by_message_id() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/transcripts/basic.jsonl");
        let s = summarize(&p);
        assert_eq!(s.title.as_deref(), Some("Dark mode toggle"));
        assert_eq!(s.first_prompt.as_deref(), Some("Add a dark mode toggle"));
        assert_eq!(s.cwd.as_deref(), Some("/tmp/app"));
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.cost_usd, Some(0.42));
        assert_eq!(s.user_msgs, 1);
        assert_eq!(s.assistant_msgs, 2); // msg_1 counted once
        assert_eq!(s.tokens.output, 70);
        assert_eq!(s.tokens.cache_read, 2100);
        assert_eq!(s.tools.get("Edit"), Some(&1));
        assert_eq!(s.files, vec!["/tmp/app/src/theme.ts".to_string()]);
    }

    #[test]
    fn counts_code_from_patches_and_commands() {
        let dir = std::env::temp_dir().join(format!("hive-code-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.jsonl");
        let lines = [
            r#"{"type":"user","timestamp":"2026-03-01T10:00:00Z","message":{"role":"user","content":"fix it"}}"#,
            r#"{"type":"assistant","timestamp":"2026-03-01T10:00:01Z","message":{"id":"m1","model":"claude-x","content":[{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"/a/b.ts"}},{"type":"tool_use","id":"t2","name":"Bash","input":{"command":"npm test -- --run"}},{"type":"tool_use","id":"t3","name":"Bash","input":{"command":"git commit -m x && git push"}},{"type":"tool_use","id":"t4","name":"Write","input":{"file_path":"/a/new.rs"}},{"type":"tool_use","id":"t5","name":"Edit","input":{"file_path":"/a/b.ts"}}],"usage":{}}}"#,
            r#"{"type":"user","timestamp":"2026-03-01T10:00:02Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1"}]},"toolUseResult":{"filePath":"/a/b.ts","structuredPatch":[{"lines":[" ctx","-old","+new","+more"]}]}}"#,
            r#"{"type":"user","timestamp":"2026-03-01T10:00:03Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","is_error":true}]},"toolUseResult":{"stdout":""}}"#,
            r#"{"type":"user","timestamp":"2026-03-01T10:00:04Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t3"}]}}"#,
            r#"{"type":"user","timestamp":"2026-03-01T10:00:05Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t4"}]},"toolUseResult":{"type":"create","filePath":"/a/new.rs","content":"a\nb\nc","structuredPatch":[]}}"#,
            r#"{"type":"user","timestamp":"2026-03-01T10:00:06Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t5","is_error":true}]}}"#,
        ];
        std::fs::write(&p, lines.join("\n")).unwrap();
        let c = summarize(&p).code;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((c.lines.added, c.lines.removed), (5, 1));
        assert_eq!((c.edits, c.edit_errors, c.files_created), (2, 1, 1));
        assert_eq!((c.commands, c.command_errors, c.tests, c.test_errors), (2, 1, 1, 1));
        assert_eq!((c.commits, c.pushes), (1, 1));
        assert_eq!(c.by_ext.get("rs").map(|l| l.added), Some(3));
        assert_eq!(c.file_edits.get("/a/b.ts"), Some(&1));
    }

    #[test]
    fn ledger_keeps_deleted_sessions() {
        let dir = std::env::temp_dir().join(format!("hive-ledger-{}", std::process::id()));
        let lp = dir.join("history.json");
        let mk = |id: &str, ts: &str| SessionSummary {
            id: id.into(), path: format!("/x/{id}.jsonl"), project: "/p".into(), project_dir: "-p".into(), size: 10, subagents: 0, bot: None,
            archived: None, gone: false, s: FileSummary { last_ts: Some(ts.into()), first_ts: Some(ts.into()), ..Default::default() },
        };
        let out = with_ledger(vec![mk("a", "2026-01-01T00:00:00Z"), mk("b", "2026-02-01T00:00:00Z")], &lp);
        assert_eq!(out.len(), 2);
        // Claude Code deleted "a": it comes back from the ledger, marked gone
        let out = with_ledger(vec![mk("b", "2026-02-01T00:00:00Z")], &lp);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(out.iter().map(|s| (s.id.as_str(), s.gone)).collect::<Vec<_>>(), vec![("b", false), ("a", true)]);
    }

    #[test]
    fn working_time_skips_idle_gaps() {
        let dir = std::env::temp_dir().join(format!("hive-work-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.jsonl");
        let rec = |ty: &str, ts: &str, content: &str| format!(r#"{{"type":"{ty}","timestamp":"{ts}","message":{{"id":"{ts}","model":"m","content":{content},"usage":{{}}}}}}"#);
        let lines = [
            rec("user", "2026-03-01T10:00:00Z", r#""do it""#),
            rec("assistant", "2026-03-01T10:04:00Z", r#"[{"type":"text","text":"ok"}]"#),
            // you read for 3 min, then ask again: working, but not Claude-busy
            rec("user", "2026-03-01T10:07:00Z", r#""more""#),
            rec("assistant", "2026-03-01T10:08:00Z", r#"[{"type":"text","text":"ok"}]"#),
            // two days later: the gap is idle
            rec("user", "2026-03-03T09:00:00Z", r#""again""#),
            rec("assistant", "2026-03-03T09:02:00Z", r#"[{"type":"text","text":"ok"}]"#),
        ];
        std::fs::write(&p, lines.join("\n")).unwrap();
        let s = summarize(&p);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(s.busy_ms, (4 + 1 + 2) * 60_000);
        // 10:00–10:08 → slots 10:00, 10:05 (2) ; 09:00–09:02 → 1 slot
        assert_eq!(s.active_slots.len(), 3);
    }

    #[test]
    #[ignore]
    fn real_history_code_totals() {
        let mut c = Code::default();
        let mut n = 0;
        let cutoff = ((chrono::Utc::now().timestamp_millis() - 30 * 86_400_000) / SLOT_MS) as u32;
        let (mut slots, mut busy, mut naive) = (std::collections::BTreeSet::<u32>::new(), 0u64, 0i64);
        for s in index(&crate::session::projects_dir(), &HashMap::new(), None) {
            if s.s.active_slots.last().map(|l| *l >= cutoff).unwrap_or(false) {
                slots.extend(s.s.active_slots.iter().filter(|x| **x >= cutoff));
                busy += s.s.busy_ms;
                let ms = |t: &Option<String>| t.as_deref().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|d| d.timestamp_millis()).unwrap_or(0);
                naive += ms(&s.s.last_ts) - ms(&s.s.first_ts);
            }
            c.merge(&s.s.code);
            n += 1;
        }
        let mut ext: Vec<_> = c.by_ext.iter().map(|(k, v)| (v.added, k.clone())).collect();
        ext.sort();
        ext.reverse();
        eprintln!("sessions {n} lines +{} -{} edits {} err {} created {} cmds {} err {} tests {} err {} builds {} err {} commits {} pushes {} prs {} reads {}", c.lines.added, c.lines.removed, c.edits, c.edit_errors, c.files_created, c.commands, c.command_errors, c.tests, c.test_errors, c.builds, c.build_errors, c.commits, c.pushes, c.prs, c.reads);
        eprintln!("30d: working {:.1}h, claude busy {:.1}h, old metric {:.1}h, active days {}", slots.len() as f64 / 12.0, busy as f64 / 3.6e6, naive as f64 / 3.6e6, slots.iter().map(|s| (*s as i64 * SLOT_MS) / 86_400_000).collect::<std::collections::BTreeSet<_>>().len());
        eprintln!("top ext {:?}", &ext[..ext.len().min(8)]);
    }

    #[test]
    #[ignore]
    fn real_archive_sessions() {
        // GHOSTTEAM_ARCHIVE=<vault>/.ghostteam/archive cargo test --lib real_archive -- --ignored --nocapture
        let Ok(arch) = std::env::var("GHOSTTEAM_ARCHIVE").map(PathBuf::from) else { return };
        let all = index(&crate::session::projects_dir(), &HashMap::new(), Some(&arch));
        let gone: Vec<_> = all.iter().filter(|s| s.gone).collect();
        let tmp = std::env::temp_dir().join("hive-real-ledger.json");
        let _ = std::fs::remove_file(&tmp);
        let with = with_ledger(all.clone(), &tmp);
        let size = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
        let _ = std::fs::remove_file(&tmp);
        eprintln!("REAL total {} archive-only {} oldest-archive-only {:?} ledger {} entries {} KB", all.len(), gone.len(), gone.iter().filter_map(|s| s.s.first_ts.clone()).min(), with.len(), size / 1024);
        let hits =  search(&crate::session::projects_dir(), "hive", Some(&arch));
        eprintln!("REAL search hits {} from archive {}", hits.len(), hits.iter().filter(|h| h.path.contains("/.ghostteam/archive/")).count());
    }

    #[test]
    fn classifies_commands() {
        assert_eq!(classify("cd ui && npx vitest run"), (true, false));
        assert_eq!(classify("cargo test --lib"), (true, false));
        assert_eq!(classify("npx vue-tsc --noEmit"), (false, true));
        assert_eq!(classify("ls -la"), (false, false));
        assert_eq!(classify("cat latest.txt"), (false, false)); // "test" inside a word doesn't count
    }

    #[test]
    fn markdown_export_contains_turns() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/transcripts/basic.jsonl");
        let md = to_markdown(&p, "Dark mode");
        assert!(md.contains("## 🧑 You\n\nAdd a dark mode toggle"));
        assert!(md.contains("Done — added the toggle."));
        assert!(md.contains("**Edit**"));
    }
}
