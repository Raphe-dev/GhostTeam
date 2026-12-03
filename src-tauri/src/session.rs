//! One PTY per running bot, each hosting a real interactive `claude` session.
//!
//! Guardrails (PLAN §3): we never use `-p`/stream-json; text reaches a session only through
//! `send_prompt`, which is called from explicit user actions (composer / approval cards).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};

use crate::state::{now_ms, Hive};
use crate::vault;

const RING_MAX: usize = 1_000_000;

pub struct Session {
    pub id: String,
    pub bot: Option<String>,
    pub session_id: String,
    pub cwd: String,
    pub started: i64,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    ring: Mutex<Vec<u8>>,
    pub alive: AtomicBool,
}

#[derive(Serialize, Clone)]
struct PtyOut<'a> {
    id: &'a str,
    data: String,
}

#[derive(Serialize, Clone)]
pub struct TranscriptLines {
    pub id: String,
    pub session_id: String,
    pub lines: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SessionRecord {
    pub session_id: String,
    pub cwd: String,
    pub started: i64,
    #[serde(default)]
    pub history: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct SessionInfo {
    pub id: String,
    pub bot: Option<String>,
    pub session_id: String,
    pub cwd: String,
    pub started: i64,
    pub alive: bool,
}

impl Session {
    pub fn info(&self) -> SessionInfo {
        SessionInfo {
            id: self.id.clone(),
            bot: self.bot.clone(),
            session_id: self.session_id.clone(),
            cwd: self.cwd.clone(),
            started: self.started,
            alive: self.alive.load(Ordering::SeqCst),
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<(), String> {
        let mut w = self.writer.lock();
        w.write_all(data).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.master.lock().resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
    }

    pub fn snapshot(&self) -> String {
        String::from_utf8_lossy(&self.ring.lock()).to_string()
    }

    pub fn kill(&self) {
        let _ = self.child.lock().kill();
    }
}

pub fn projects_dir() -> PathBuf {
    crate::env::claude_home().join("projects")
}

/// Finds `<profile>/projects/*/<session_id>.jsonl` (the profile is `~/.claude` unless another is picked).
pub fn find_transcript(session_id: &str) -> Option<PathBuf> {
    let name = format!("{session_id}.jsonl");
    std::fs::read_dir(projects_dir()).ok()?.filter_map(|e| e.ok()).map(|e| e.path().join(&name)).find(|p| p.is_file())
}

pub fn record_path(vault: &Path, bot: &str) -> PathBuf {
    vault.join(".ghostteam").join("sessions").join(format!("{bot}.json"))
}

pub fn read_record(vault: &Path, bot: &str) -> Option<SessionRecord> {
    vault::check_bot_id(bot).ok()?;
    serde_json::from_str(&std::fs::read_to_string(record_path(vault, bot)).ok()?).ok()
}

/// Every bot is a top-level interactive session. If GhostTeam itself was launched from inside a Claude Code
/// session (e.g. `tauri dev` run by an agent), the parent's markers leak into the PTY and the new
/// `claude` thinks it is a child session: it then writes no transcript and no history, so the chat stays empty.
pub(crate) fn scrub_env(cmd: &mut CommandBuilder) {
    let inherited: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| k == "CLAUDECODE" || k == "CLAUDE_PID" || k == "CLAUDE_EFFORT" || k == "AI_AGENT" || k.starts_with("CLAUDE_CODE_"))
        .collect();
    for k in inherited {
        cmd.env_remove(k);
    }
    // the Claude Code profile picked in GhostTeam, not whichever one GhostTeam happened to be launched with
    match crate::env::claude_config_dir() {
        Some(d) => cmd.env("CLAUDE_CONFIG_DIR", d),
        None => cmd.env_remove("CLAUDE_CONFIG_DIR"),
    }
}

fn quote(s: &str) -> String {
    if cfg!(windows) {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Per-bot `--settings` file: observational hooks that forward to GhostTeam. Never touches ~/.claude.
/// Extra folders the bot can work in besides its working folder: the bot's own vault folder (when it
/// works elsewhere) plus any the user added. Injected as `permissions.additionalDirectories`, which,
/// unlike `--add-dir`, doesn't stop the session on a trust prompt.
pub fn extra_dirs(bot: &crate::vault::Bot, cwd: &str) -> Vec<String> {
    let norm = |s: &str| s.trim_end_matches('/').to_string();
    let mut out: Vec<String> = vec![];
    if norm(cwd) != norm(&bot.dir) {
        out.push(norm(&bot.dir));
    }
    if let Some(list) = bot.profile.extra.get("add_dirs").and_then(|v| v.as_array()) {
        for d in list.iter().filter_map(|v| v.as_str()) {
            let d = norm(d);
            if Path::new(&d).is_dir() && d != norm(cwd) && !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

fn write_settings(vault: &Path, bot: &str, bot_dir: &str, extra: &[String]) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cmd = format!("{} hook", quote(&exe.to_string_lossy()));
    let h = |matcher: bool| {
        let mut v = serde_json::json!({ "hooks": [{ "type": "command", "command": cmd, "timeout": 5 }] });
        if matcher {
            v["matcher"] = "*".into();
        }
        serde_json::json!([v])
    };
    let settings = serde_json::json!({
        "hooks": {
            "SessionStart": h(false),
            "UserPromptSubmit": h(false),
            "PreToolUse": h(true),
            "PostToolUse": h(true),
            "Notification": h(false),
            "Stop": h(false),
            "SessionEnd": h(false),
            // answered from GhostTeam's chat; waits up to an hour, then the terminal prompt takes over
            "PermissionRequest": [{ "matcher": "*", "hooks": [{ "type": "command", "command": cmd, "timeout": 3600 }] }],
        },
        // Claude Code hands its status line the plan limits (5-hour session, weekly) and session stats;
        // `hive statusline` forwards them to the Usage tab, then shows your own status line if you have one.
        "statusLine": { "type": "command", "command": format!("{} statusline", quote(&exe.to_string_lossy())), "padding": 0 },
        // Let the bot read the vault and maintain its own folder (memory, reports) without
        // an --add-dir trust prompt on every launch. `//` marks an absolute path in rule syntax.
        "permissions": { "allow": [
            format!("Read(/{}/**)", vault.to_string_lossy()),
            format!("Edit(/{bot_dir}/**)"),
            format!("Write(/{bot_dir}/**)"),
        ], "additionalDirectories": extra }
    });
    let dir = vault.join(".ghostteam").join("settings");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join(format!("{bot}.json"));
    std::fs::write(&p, serde_json::to_string_pretty(&settings).unwrap()).map_err(|e| e.to_string())?;
    Ok(p)
}

fn write_mcp_config(hive: &Hive, vault: &Path, bot: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cfg = serde_json::json!({
        "mcpServers": { "ghostteam": {
            "type": "stdio",
            "command": exe.to_string_lossy(),
            "args": ["mcp", "--bot", bot],
            "env": { "GHOSTTEAM_PORT": hive.hook_port.read().to_string(), "GHOSTTEAM_TOKEN": hive.token_for(bot), "GHOSTTEAM_BOT": bot }
        } }
    });
    let p = vault.join(".ghostteam").join("settings").join(format!("{bot}.mcp.json"));
    std::fs::write(&p, serde_json::to_string_pretty(&cfg).unwrap()).map_err(|e| e.to_string())?;
    Ok(p)
}

#[derive(Deserialize, Default)]
pub struct StartOpts {
    #[serde(default)]
    pub fresh: bool,
    #[serde(default)]
    pub prompt: Option<String>,
    /// resume this earlier session of the bot instead of its current one (Sessions panel → Switch)
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub cols: Option<u16>,
    #[serde(default)]
    pub rows: Option<u16>,
}

/// Starts (or resumes) a bot's interactive Claude Code session.
pub fn start_bot(hive: &Arc<Hive>, bot_id: &str, opts: StartOpts) -> Result<SessionInfo, String> {
    if let Some(s) = hive.sessions.lock().get(bot_id) {
        if s.alive.load(Ordering::SeqCst) {
            return Ok(s.info());
        }
    }
    let vault = hive.vault()?;
    let bot = vault::read_bot(&vault, bot_id)?;
    let p = &bot.profile;
    let claude = hive.claude_bin.read().clone().ok_or("Claude Code CLI not found. Install it and restart GhostTeam.")?;

    let mut record = read_record(&vault, bot_id);
    // an earlier session picked in the Sessions panel: only one of this bot's own, and only if Claude Code still has it
    let picked = match opts.session.as_deref().filter(|s| !s.is_empty()) {
        Some(sid) => {
            let known = record.as_ref().map(|r| r.session_id == sid || r.history.iter().any(|h| h == sid)).unwrap_or(false);
            if !known {
                return Err("That session doesn't belong to this bot.".into());
            }
            let path = find_transcript(sid).ok_or("Claude Code no longer has that session.")?;
            let cwd = transcript_cwd(&path).ok_or("Couldn't find which folder that session ran in.")?;
            if !Path::new(&cwd).is_dir() {
                return Err(format!("That session ran in {cwd}, which no longer exists."));
            }
            Some((sid.to_string(), cwd))
        }
        None => None,
    };
    let resume = picked.is_some()
        || (!opts.fresh && record.as_ref().map(|r| find_transcript(&r.session_id).is_some() && same_dir(&r.cwd, &bot.resolved_cwd)).unwrap_or(false));
    let (session_id, cwd) = if let Some(p) = picked {
        p
    } else if resume {
        let r = record.as_ref().unwrap();
        (r.session_id.clone(), r.cwd.clone())
    } else {
        (uuid::Uuid::new_v4().to_string(), bot.resolved_cwd.clone())
    };

    let settings = write_settings(&vault, bot_id, &bot.dir, &extra_dirs(&bot, &cwd))?;
    let mut args: Vec<String> = vec![];
    if resume {
        args.extend(["--resume".into(), session_id.clone()]);
    } else {
        args.extend(["--session-id".into(), session_id.clone()]);
    }
    args.extend(["--settings".into(), settings.to_string_lossy().to_string()]);
    args.extend(["-n".into(), format!("GhostTeam · {}", p.name)]);
    if let Some(m) = p.model.as_ref().filter(|m| !m.is_empty() && *m != "default") {
        args.extend(["--model".into(), m.clone()]);
    }
    if let Some(e) = p.effort.as_ref().filter(|m| !m.is_empty() && *m != "default") {
        args.extend(["--effort".into(), e.clone()]);
    }
    if let Some(pm) = p.permission_mode.as_ref().filter(|m| !m.is_empty() && *m != "default") {
        args.extend(["--permission-mode".into(), pm.clone()]);
    }
    if p.chrome {
        args.push("--chrome".into());
    }
    if p.orchestrator {
        let mcp = write_mcp_config(hive, &vault, bot_id)?;
        args.extend(["--mcp-config".into(), mcp.to_string_lossy().to_string()]);
    }
    // Identity (PLAN §5.3, fallback chosen after the M0 spike): `--add-dir` triggers a trust prompt on
    // every new session, so the bot's CLAUDE.md (+ its @MEMORY.md import) is inlined into the system
    // prompt instead. When the bot works in its own folder, Claude Code loads CLAUDE.md natively.
    args.extend(["--append-system-prompt".into(), identity_prompt(&vault, &bot, &cwd, !resume)]);
    if let Some(prompt) = opts.prompt.as_ref().filter(|s| !s.trim().is_empty()) {
        args.push(prompt.clone());
    }

    let mut cmd = CommandBuilder::new(&claude);
    cmd.args(&args);
    cmd.cwd(&cwd);
    scrub_env(&mut cmd);
    cmd.env("PATH", &hive.env_path);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("GHOSTTEAM_PORT", hive.hook_port.read().to_string());
    cmd.env("GHOSTTEAM_TOKEN", hive.token_for(bot_id));
    cmd.env("GHOSTTEAM_BOT", bot_id);

    let session = spawn(hive, bot_id.to_string(), Some(bot_id.to_string()), session_id.clone(), cwd.clone(), cmd, &opts)?;

    // persist PTY ↔ session-id mapping for resume
    let mut rec = record.take().unwrap_or(SessionRecord { session_id: session_id.clone(), cwd: cwd.clone(), started: now_ms(), history: vec![] });
    if rec.session_id != session_id {
        let old = rec.session_id.clone();
        rec.history.retain(|h| *h != session_id && *h != old);
        rec.history.push(old);
        // keep the 50 most recent (newest last)
        let n = rec.history.len();
        if n > 50 {
            rec.history.drain(..n - 50);
        }
    }
    rec.session_id = session_id;
    rec.cwd = cwd;
    rec.started = now_ms();
    let _ = std::fs::write(record_path(&vault, bot_id), serde_json::to_string_pretty(&rec).unwrap());

    hive.set_status(bot_id, if opts.prompt.is_some() { "working" } else { "starting" }, None, None);
    hive.push_feed("status", Some(bot_id), format!("{} {}", p.name, if resume { "resumed its session" } else { "started a new session" }), None, None);
    Ok(session.info())
}

/// A session is only resumed in the folder it started in; switching folders starts fresh
/// (Claude Code keys transcripts and project CLAUDE.md by working directory).
fn same_dir(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

#[derive(Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    pub exists: bool,
    /// CLAUDE.md files Claude Code will load for this folder (the folder itself and its parents)
    pub claude_md: Vec<String>,
    pub has_dot_claude: bool,
    pub git_branch: Option<String>,
}

pub fn folder_info(path: &str) -> FolderInfo {
    let p = Path::new(path);
    let mut claude_md = vec![];
    let home = dirs::home_dir();
    for dir in p.ancestors() {
        for f in ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"] {
            let c = dir.join(f);
            if c.is_file() {
                claude_md.push(c.to_string_lossy().to_string());
            }
        }
        if home.as_deref() == Some(dir) {
            break;
        }
    }
    let git_branch = p.ancestors().find_map(|d| {
        let head = std::fs::read_to_string(d.join(".git/HEAD")).ok()?;
        Some(head.trim().strip_prefix("ref: refs/heads/").unwrap_or(&head.trim()[..head.trim().len().min(8)]).to_string())
    });
    FolderInfo {
        path: path.to_string(),
        name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string()),
        exists: p.is_dir(),
        claude_md,
        has_dot_claude: p.join(".claude").is_dir(),
        git_branch,
    }
}

/// The working folder a transcript was recorded in (its first record that carries `cwd`).
pub fn transcript_cwd(path: &Path) -> Option<String> {
    use std::io::BufRead;
    let f = std::fs::File::open(path).ok()?;
    std::io::BufReader::new(f).lines().map_while(Result::ok).take(200).find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(&l).ok()?;
        v["cwd"].as_str().map(|s| s.to_string())
    })
}

/// The newest handoff note (`Journal/*handoff*.md`, written by "Save & start fresh"), if under 14 days old.
pub fn latest_handoff(bot_dir: &Path) -> Option<(String, String)> {
    let rd = std::fs::read_dir(bot_dir.join("Journal")).ok()?;
    let newest = rd
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.contains("handoff") && n.ends_with(".md")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)?;
    if newest.0.elapsed().map(|d| d.as_secs() > 14 * 86_400).unwrap_or(true) {
        return None;
    }
    let text = std::fs::read_to_string(&newest.1).ok()?;
    let text: String = text.chars().take(12_000).collect();
    Some((newest.1.file_name()?.to_string_lossy().to_string(), text))
}

/// Builds the appended system prompt that gives a bot its identity and memory. A fresh session also gets
/// the bot's latest handoff note, so it picks up where the previous session left off.
pub fn identity_prompt(vault: &Path, bot: &vault::Bot, cwd: &str, fresh: bool) -> String {
    let dir = Path::new(&bot.dir);
    let p = &bot.profile;
    let mut out = format!(
        "You are {name} ({role}), a persistent bot in the user's GhostTeam crew. Your home folder is {d} and the shared vault is {v}. \
         Keep {d}/MEMORY.md up to date with durable learnings.\n\n\
         Answers vs reports (this overrides older guidance in your CLAUDE.md): the user reads your replies in GhostTeam's chat. \
         For quick questions and small results (roughly under 15 lines), answer in the chat and do not write a report file. \
         Write a report to {d}/Reports/YYYY-MM-DD-<short-task>.md (with status/summary/links frontmatter) only when the work is \
         substantial, when someone asks for a report, or when the task came from the Orchestrator or a schedule.\n\n\
         Speaking: GhostTeam reads your chat replies aloud itself when the user turns on its voice (🔊 in the chat box). Never \
         speak through the Mac yourself (no `say`, no osascript, no audio players): it would talk over GhostTeam's voice and \
         can't be stopped from the app. If you're asked to say something out loud, just write it as your reply, short and \
         easy to listen to; if their voice is off, mention they can turn it on with 🔊.",
        name = p.name,
        role = p.role,
        d = bot.dir,
        v = vault.display()
    );
    if p.name != bot.id {
        out.push_str(&format!(
            "\n\nYour name is now {name}: the user renamed you from {id}. Your CLAUDE.md and older notes may still say {id}; \
             answer to {name}. Your folder keeps its original name, so the paths above are unchanged.",
            name = p.name,
            id = bot.id
        ));
    }
    if Path::new(cwd) != dir {
        let claude = std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap_or_default();
        let memory = std::fs::read_to_string(dir.join("MEMORY.md")).unwrap_or_default();
        let claude = claude.replace("@MEMORY.md", "");
        out.push_str(&format!("\n\n<bot-identity file=\"{d}/CLAUDE.md\">\n{claude}\n</bot-identity>\n\n<bot-memory file=\"{d}/MEMORY.md\">\n{memory}\n</bot-memory>", d = bot.dir));
    }
    if p.orchestrator && !vault::list_teams(vault).is_empty() {
        out.push_str(
            "\n\nThe user groups bots into teams (shown as `team:` in list_bots), often one team per business. A message that starts \
             with [Team: <name>] is about that team: propose work only to bots on that team, and keep other teams' information out of it.",
        );
    }
    if let Some(team) = vault::team_of(vault, bot) {
        let mates: Vec<String> = vault::list_bots(vault)
            .into_iter()
            .filter(|b| b.id != bot.id && b.profile.extra.get("team").and_then(|v| v.as_str()) == Some(team.id.as_str()))
            .map(|b| format!("{} ({})", b.profile.name, b.profile.role))
            .collect();
        let memory: String = std::fs::read_to_string(Path::new(&team.dir).join("MEMORY.md")).unwrap_or_default().chars().take(16_000).collect();
        out.push_str(&format!(
            "\n\nYou are on the \"{name}\" team{with}. The team's shared memory is {d}/MEMORY.md: when you learn something every \
             teammate should know about this business or area (customers, products, voice, decisions, conventions), add it there; \
             keep your own working notes in your MEMORY.md. Other teams in the vault belong to other businesses: don't carry their \
             information into this team's work.\n<team-memory file=\"{d}/MEMORY.md\">\n{memory}\n</team-memory>",
            name = team.name,
            with = if mates.is_empty() { String::new() } else { format!(" with {}", mates.join(", ")) },
            d = team.dir
        ));
    }
    if fresh {
        if let Some((name, text)) = latest_handoff(dir) {
            out.push_str(&format!(
                "\n\nThis is a fresh session. Your previous session left this handoff note ({d}/Journal/{name}). \
                 Use it for context; don't act on it unless the user asks.\n<last-handoff>\n{text}\n</last-handoff>",
                d = bot.dir
            ));
        }
    }
    out
}

#[derive(Serialize)]
pub struct BotSessions {
    pub current: Option<String>,
    /// earlier sessions, newest first
    pub history: Vec<String>,
    pub handoff: Option<String>,
}

pub fn bot_sessions(vault: &Path, bot_id: &str) -> BotSessions {
    let r = read_record(vault, bot_id);
    let dir = vault::read_bot(vault, bot_id).ok().map(|b| PathBuf::from(b.dir));
    BotSessions {
        current: r.as_ref().map(|r| r.session_id.clone()),
        history: r.map(|r| r.history.into_iter().rev().collect()).unwrap_or_default(),
        handoff: dir.and_then(|d| latest_handoff(&d)).map(|(n, _)| n),
    }
}

/// Opens a plain `claude --resume <id>` terminal (Claude Code Manager → Resume).
pub fn start_resume(hive: &Arc<Hive>, session_id: &str, cwd: &str) -> Result<SessionInfo, String> {
    // a session id is a UUID: never let it be read as another CLI flag
    if session_id.is_empty() || session_id.starts_with('-') || !session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Not a Claude Code session id".into());
    }
    let id = format!("cc-{session_id}");
    if let Some(s) = hive.sessions.lock().get(&id) {
        if s.alive.load(Ordering::SeqCst) {
            return Ok(s.info());
        }
    }
    let claude = hive.claude_bin.read().clone().ok_or("Claude Code CLI not found")?;
    // A folder that's gone falls back to home so the terminal still opens. files::roots() never treats
    // home itself as a browsable root, so this doesn't widen what the Files panel can read.
    let cwd = if Path::new(cwd).is_dir() { cwd.to_string() } else { dirs::home_dir().unwrap_or_default().to_string_lossy().to_string() };
    let mut cmd = CommandBuilder::new(&claude);
    cmd.args(["--resume", session_id]);
    cmd.cwd(&cwd);
    scrub_env(&mut cmd);
    cmd.env("PATH", &hive.env_path);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    let s = spawn(hive, id, None, session_id.to_string(), cwd, cmd, &StartOpts::default())?;
    Ok(s.info())
}

fn spawn(
    hive: &Arc<Hive>,
    id: String,
    bot: Option<String>,
    session_id: String,
    cwd: String,
    cmd: CommandBuilder,
    opts: &StartOpts,
) -> Result<Arc<Session>, String> {
    let pty = native_pty_system();
    let pair = pty
        .openpty(PtySize { rows: opts.rows.unwrap_or(40), cols: opts.cols.unwrap_or(120), pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let child = pair.slave.spawn_command(cmd).map_err(|e| format!("Failed to start claude: {e}"))?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

    let session = Arc::new(Session {
        id: id.clone(),
        bot: bot.clone(),
        session_id: session_id.clone(),
        cwd,
        started: now_ms(),
        master: Mutex::new(pair.master),
        writer: Mutex::new(writer),
        child: Mutex::new(child),
        ring: Mutex::new(Vec::with_capacity(64 * 1024)),
        alive: AtomicBool::new(true),
    });
    hive.sessions.lock().insert(id.clone(), session.clone());
    hive.emit("session", session.info());

    // PTY reader → UI events (UTF-8 safe across chunk boundaries)
    {
        let hive = hive.clone();
        let s = session.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 64 * 1024];
            let mut carry: Vec<u8> = vec![];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        {
                            let mut ring = s.ring.lock();
                            ring.extend_from_slice(&buf[..n]);
                            if ring.len() > RING_MAX {
                                let cut = ring.len() - RING_MAX * 3 / 4;
                                ring.drain(0..cut);
                            }
                        }
                        carry.extend_from_slice(&buf[..n]);
                        let (text, rest) = match std::str::from_utf8(&carry) {
                            Ok(t) => (t.to_string(), vec![]),
                            Err(e) if e.error_len().is_none() => {
                                let valid = e.valid_up_to();
                                (String::from_utf8_lossy(&carry[..valid]).to_string(), carry[valid..].to_vec())
                            }
                            Err(_) => (String::from_utf8_lossy(&carry).to_string(), vec![]),
                        };
                        carry = rest;
                        // Claude Code's first-run folder trust dialog comes before any hook: surface it
                        if let Some(b) = &s.bot {
                            if text.contains("Quick safety check") || text.contains("Do you trust the files in this folder") {
                                hive.set_status(b, "needs_you", Some("First time in this folder: Claude Code asks whether you trust it".into()), None);
                            }
                        }
                        if !text.is_empty() {
                            hive.emit("pty-output", PtyOut { id: &s.id, data: text });
                        }
                    }
                }
            }
            s.alive.store(false, Ordering::SeqCst);
            if let Some(b) = &s.bot {
                crate::hooks::clear_prompts(&hive, b, |_| true);
                crate::usage::forget_session(&hive, b);
            }
            let _ = s.child.lock().wait();
            hive.emit("session", s.info());
            if let Some(b) = &s.bot {
                crate::limits::clear(&hive, b);
                hive.set_status(b, "stopped", None, None);
            }
        });
    }

    // Transcript tailer: ~/.claude/projects/<cwd>/<session-id>.jsonl → structured chat view
    {
        let hive = hive.clone();
        let s = session.clone();
        std::thread::spawn(move || {
            let mut path: Option<PathBuf> = None;
            let mut offset: u64 = 0;
            let mut partial = String::new();
            let mut last_round = false;
            loop {
                if path.is_none() {
                    // Always read from the start: the UI de-duplicates records by uuid, and skipping to
                    // the end when the file already existed could drop the first message of a fast start.
                    path = find_transcript(&s.session_id);
                }
                if let Some(p) = &path {
                    if let Ok(mut f) = std::fs::File::open(p) {
                        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                        if len > offset {
                            use std::io::Seek;
                            let _ = f.seek(std::io::SeekFrom::Start(offset));
                            let mut chunk = String::new();
                            let mut raw = vec![];
                            if f.take(len - offset).read_to_end(&mut raw).is_ok() {
                                offset = len;
                                chunk.push_str(&String::from_utf8_lossy(&raw));
                                partial.push_str(&chunk);
                                let mut lines: Vec<String> = vec![];
                                while let Some(i) = partial.find('\n') {
                                    let line = partial[..i].trim().to_string();
                                    partial.drain(..=i);
                                    if !line.is_empty() {
                                        lines.push(line);
                                    }
                                }
                                // Esc-interrupting a turn fires no Stop hook; Claude Code only records it in the
                                // transcript. Without this the bot would show "working" until its next prompt.
                                if let Some(b) = s.bot.as_deref().filter(|_| lines.iter().any(|l| is_interrupt(l))) {
                                    if hive.status.lock().get(b).map(|st| st.status == "working").unwrap_or(false) {
                                        hive.set_status(b, "idle", None, None);
                                    }
                                }
                                if let Some(b) = s.bot.as_deref() {
                                    crate::limits::on_lines(&hive, b, s.started, &lines);
                                }
                                if !lines.is_empty() {
                                    hive.emit("transcript", TranscriptLines { id: s.id.clone(), session_id: s.session_id.clone(), lines });
                                }
                            }
                        }
                    }
                }
                if last_round {
                    break;
                }
                if !s.alive.load(Ordering::SeqCst) {
                    last_round = true;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
    }
    Ok(session)
}

pub fn get(hive: &Hive, id: &str) -> Result<Arc<Session>, String> {
    hive.sessions.lock().get(id).cloned().filter(|s| s.alive.load(Ordering::SeqCst)).ok_or_else(|| format!("{id} is not running"))
}

/// Sends user-authored text into the session: bracketed paste, then Enter.
pub fn send_prompt(hive: &Hive, id: &str, text: &str) -> Result<(), String> {
    let s = get(hive, id)?;
    crate::limits::clear(hive, id);
    let clean = text.replace("\x1b[201~", "").replace("\r\n", "\n");
    s.write(format!("\x1b[200~{clean}\x1b[201~").as_bytes())?;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        let _ = s.write(b"\r");
    });
    Ok(())
}

pub fn stop(hive: &Hive, id: &str) -> Result<(), String> {
    let s = get(hive, id)?;
    // graceful: Ctrl-C clears any in-progress input, then /exit
    let _ = s.write(b"\x03");
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = s.write(b"/exit\r");
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            if !s.alive.load(Ordering::SeqCst) {
                return;
            }
        }
        s.kill();
    });
    Ok(())
}

/// A transcript record saying the user interrupted the turn (`[Request interrupted by user]`,
/// or `… for tool use]` when it happened mid-tool).
fn is_interrupt(line: &str) -> bool {
    if !line.contains("[Request interrupted by user") {
        return false;
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return false };
    if v["type"] != "user" {
        return false;
    }
    let c = &v["message"]["content"];
    let text = |s: &str| s.trim_start().starts_with("[Request interrupted by user");
    match c {
        serde_json::Value::String(s) => text(s),
        serde_json::Value::Array(a) => a.iter().any(|b| b["type"] == "text" && b["text"].as_str().map(text).unwrap_or(false)),
        _ => false,
    }
}

pub fn read_lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.to_string()).collect()).unwrap_or_default()
}

#[cfg(test)]
mod handoff_tests {
    use super::*;

    #[test]
    fn detects_interrupt_records() {
        assert!(is_interrupt(r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#));
        assert!(is_interrupt(r#"{"type":"user","message":{"role":"user","content":"[Request interrupted by user for tool use]"}}"#));
        // the bot quoting the phrase isn't an interrupt
        assert!(!is_interrupt(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#));
        assert!(!is_interrupt(r#"{"type":"user","message":{"content":"why did I see [Request interrupted by user]?"}}"#));
    }

    #[test]
    fn team_memory_reaches_members_only() {
        let v = std::env::temp_dir().join(format!("hive-teamprompt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&v);
        std::fs::create_dir_all(&v).unwrap();
        let t = vault::create_team(&v, "Acme").unwrap();
        std::fs::write(Path::new(&t.dir).join("MEMORY.md"), "Acme sells anvils to coyotes.").unwrap();
        let md = |team: Option<&str>, role: &str| {
            let mut extra = serde_json::Map::new();
            if let Some(t) = team {
                extra.insert("team".into(), t.into());
            }
            let p = vault::BotProfile { name: String::new(), role: role.into(), avatar: String::new(), color: String::new(), model: None, effort: None,
                permission_mode: None, chrome: false, orchestrator: false, cwd: None, projects: vec![], extra };
            vault::render_bot_md(&p, "")
        };
        vault::write_bot(&v, "Writer", &md(Some("Acme"), "Writes copy"), "# Writer", true).unwrap();
        vault::write_bot(&v, "Designer", &md(Some("Acme"), "Designs pages"), "# Designer", true).unwrap();
        vault::write_bot(&v, "Solo", &md(None, "Personal helper"), "# Solo", true).unwrap();
        let w = vault::read_bot(&v, "Writer").unwrap();
        let solo = vault::read_bot(&v, "Solo").unwrap();
        let pw = identity_prompt(&v, &w, &w.dir, false);
        assert!(pw.contains("Acme sells anvils"), "{pw}");
        assert!(pw.contains("on the \"Acme\" team with") && pw.contains("Designer") && !pw.contains("Solo ("));
        assert!(!identity_prompt(&v, &solo, &solo.dir, false).contains("anvils"));
        let _ = std::fs::remove_dir_all(&v);
    }

    #[test]
    fn finds_newest_handoff_and_transcript_cwd() {
        let d = std::env::temp_dir().join(format!("hive-handoff-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Journal")).unwrap();
        assert!(latest_handoff(&d).is_none());
        std::fs::write(d.join("Journal/2026-01-01-notes.md"), "not a handoff").unwrap();
        std::fs::write(d.join("Journal/2026-12-01-0900-handoff.md"), "older").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("Journal/2026-12-02-1000-handoff.md"), "working on X; next: Y").unwrap();
        let (name, text) = latest_handoff(&d).unwrap();
        assert_eq!(name, "2026-12-02-1000-handoff.md");
        assert_eq!(text, "working on X; next: Y");

        let t = d.join("t.jsonl");
        std::fs::write(&t, "{\"type\":\"summary\"}\n{\"type\":\"user\",\"cwd\":\"/repo/app\"}\n").unwrap();
        assert_eq!(transcript_cwd(&t).as_deref(), Some("/repo/app"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
