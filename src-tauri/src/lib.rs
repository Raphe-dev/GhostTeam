//! GhostTeam — a local bot team for Claude Code.

pub mod attribution;
pub mod env;
pub mod files;
pub mod git;
pub mod hooks;
pub mod index;
pub mod mcp;
pub mod orchestrator;
pub mod schedules;
pub mod session;
pub mod state;
pub mod usage;
pub mod vault;
pub mod voice;
pub mod tts;
pub mod limits;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{Manager, State};

use state::{now_ms, Hive};

type H<'a> = State<'a, Arc<Hive>>;
type R<T> = Result<T, String>;

static WATCHER: Mutex<Option<notify::RecommendedWatcher>> = Mutex::new(None);

// ───────────────────────────── app state ─────────────────────────────

#[derive(Serialize)]
struct AppState {
    vault: Option<String>,
    ntfy_topic: Option<String>,
    claude_bin: Option<String>,
    /// the Claude Code profile bots use (its config folder)
    claude_home: String,
    hook_port: u16,
    statuses: Vec<state::BotStatus>,
    sessions: Vec<session::SessionInfo>,
    approvals: Vec<state::Approval>,
    feed: Vec<state::FeedItem>,
    prompts: Vec<state::Prompt>,
    platform: String,
}

#[tauri::command]
fn fs_list(hive: H, dir: String) -> R<Vec<files::FsEntry>> {
    files::list(&hive, &dir)
}

#[tauri::command]
fn fs_read(hive: H, path: String) -> R<files::FileView> {
    files::read(&hive, &path)
}

#[tauri::command]
async fn open_with(hive: H<'_>, path: String, project: Option<String>, app: Option<String>) -> R<Option<String>> {
    let h = hive.inner().clone();
    tauri::async_runtime::spawn_blocking(move || files::open_with(&h, &path, project.as_deref(), app.as_deref())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_editors() -> R<Vec<files::Editor>> {
    tauri::async_runtime::spawn_blocking(files::list_editors).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn focus_chrome_tab(tab_id: Option<i64>, url: Option<String>) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || files::focus_chrome_tab(tab_id, url)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn usage_state(hive: H) -> usage::Usage {
    usage::current(&hive)
}

#[tauri::command]
async fn usage_probe(hive: H<'_>) -> Result<String, String> {
    let hive = hive.inner().clone();
    tauri::async_runtime::spawn_blocking(move || usage::probe(&hive)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn usage_set_limits(hive: H, limits: usage::Limits) {
    usage::set_limits(&hive, limits)
}

#[tauri::command]
fn get_state(hive: H) -> AppState {
    let cfg = hive.config.read().clone();
    AppState {
        vault: hive.vault().ok().map(|p| p.to_string_lossy().to_string()),
        ntfy_topic: cfg.ntfy_topic,
        claude_bin: hive.claude_bin.read().clone(),
        claude_home: env::claude_home().to_string_lossy().to_string(),
        hook_port: *hive.hook_port.read(),
        statuses: hive.status.lock().values().cloned().collect(),
        sessions: hive.sessions.lock().values().map(|s| s.info()).collect(),
        approvals: hive.approvals.lock().clone(),
        feed: hive.feed.lock().clone(),
        prompts: hooks::pending_prompts(&hive),
        platform: std::env::consts::OS.into(),
    }
}

#[tauri::command]
async fn env_check(hive: H<'_>) -> R<Vec<env::Check>> {
    let (p, c) = (hive.env_path.clone(), hive.claude_bin.read().clone());
    tauri::async_runtime::spawn_blocking(move || env::env_check(&p, &c)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn claude_installs(hive: H<'_>) -> R<Vec<env::ClaudeInstall>> {
    let p = hive.env_path.clone();
    tauri::async_runtime::spawn_blocking(move || env::find_all_claude(&p)).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn set_claude_bin(hive: H, path: String) -> R<()> {
    if !std::path::Path::new(&path).is_file() {
        return Err(format!("Not a file: {path}"));
    }
    *hive.claude_bin.write() = Some(path.clone());
    hive.config.write().claude_bin = Some(path);
    hive.save_config()
}

// ───────────────────────────── voice ─────────────────────────────

#[tauri::command]
fn voice_status() -> voice::Status {
    voice::status()
}

#[tauri::command]
async fn voice_download(hive: H<'_>) -> R<()> {
    let app = hive.app.clone();
    tauri::async_runtime::spawn_blocking(move || voice::download(app)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn voice_start(hive: H<'_>) -> R<()> {
    let app = hive.app.clone();
    tauri::async_runtime::spawn_blocking(move || voice::start(app)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn voice_stop(cancel: bool, hints: Option<String>) -> R<voice::Heard> {
    tauri::async_runtime::spawn_blocking(move || voice::stop(cancel, hints.as_deref().unwrap_or(""))).await.map_err(|e| e.to_string())?
}

// Natural bot voices (Pocket TTS, local)

#[tauri::command]
fn tts_status() -> tts::Status {
    tts::status()
}

/// Voice model download progress as `tts-progress` events: (lang, bytes so far, about how many).
fn progress(app: &tauri::AppHandle, lang: &str) -> impl Fn(u64, u64) {
    let (app, lang) = (app.clone(), lang.to_string());
    move |got, total| {
        let _ = tauri::Emitter::emit(&app, "tts-progress", (&lang, got, total));
    }
}

#[tauri::command]
async fn tts_install() -> R<()> {
    tauri::async_runtime::spawn_blocking(tts::install).await.map_err(|e| e.to_string())?
}

/// Starts (and the first time downloads) the voice model for a language, so the first reply isn't slow.
#[tauri::command]
async fn tts_prepare(hive: H<'_>, lang: String) -> R<()> {
    let app = hive.app.clone();
    tauri::async_runtime::spawn_blocking(move || tts::ensure(&lang, &progress(&app, &lang)).map(|_| ())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn tts_speak(hive: H<'_>, text: String, lang: String, voice: Option<String>) -> R<tauri::ipc::Response> {
    let app = hive.app.clone();
    let wav = tauri::async_runtime::spawn_blocking(move || tts::speak(&text, &lang, voice.as_deref(), &progress(&app, &lang))).await.map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(wav))
}

/// Bots whose replies are read aloud: their prompts get a note to write for listening.
#[tauri::command]
fn limits_state(hive: H) -> (bool, Vec<limits::LimitHit>) {
    (limits::auto_on(&hive), limits::current())
}

#[tauri::command]
fn set_auto_continue(hive: H, on: bool) -> R<()> {
    limits::set_auto(&hive, on)
}

#[tauri::command]
fn set_spoken_bots(bots: Vec<String>) {
    hooks::set_spoken_bots(bots)
}

#[tauri::command]
async fn tts_remove() -> R<()> {
    tauri::async_runtime::spawn_blocking(tts::remove).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_mic_settings() -> R<()> {
    voice::open_mic_settings()
}

#[tauri::command]
fn claude_profiles() -> Vec<env::ClaudeProfile> {
    env::find_profiles()
}

/// Picks the Claude Code profile bots use. Running sessions keep theirs; new ones use this.
#[tauri::command]
fn set_claude_profile(hive: H, dir: String) -> R<()> {
    let d = env::known_profile(&dir).ok_or("Unknown Claude Code profile")?;
    let is_default = d.canonicalize().ok() == env::default_claude_home().canonicalize().ok();
    env::set_claude_home(if is_default { None } else { Some(d.clone()) });
    hive.config.write().claude_config_dir = if is_default { None } else { Some(d.to_string_lossy().to_string()) };
    hive.save_config()
}

#[tauri::command]
fn set_vault(hive: H, path: String, starters: Vec<String>) -> R<()> {
    let p = PathBuf::from(&path);
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    vault::init_vault(&p, &starters)?;
    hive.config.write().vault = Some(path);
    hive.save_config()?;
    hive.load_feed();
    files::scope_assets(&hive);
    start_watcher(hive.inner().clone());
    hive.push_feed("system", None, "Vault opened", Some(p.to_string_lossy().to_string()), None);
    Ok(())
}

#[tauri::command]
fn set_ntfy(hive: H, topic: Option<String>) -> R<()> {
    hive.config.write().ntfy_topic = topic;
    hive.save_config()
}

#[tauri::command]
fn test_notification(hive: H) {
    let topic = hive.config.read().ntfy_topic.clone();
    use tauri_plugin_notification::NotificationExt;
    let _ = hive.app.notification().builder().title("GhostTeam").body("Notifications are working 🐝").show();
    if let Some(t) = topic.filter(|t| !t.is_empty()) {
        std::thread::spawn(move || env::ntfy(&t, "GhostTeam", "Notifications are working"));
    }
}

// ───────────────────────────── bots ─────────────────────────────

#[tauri::command]
fn list_bots(hive: H) -> R<Vec<vault::Bot>> {
    Ok(vault::list_bots(&hive.vault()?))
}

/// Stops the bot if it's running, then moves its folder to Archive/Bots/ (nothing is erased).
#[tauri::command]
fn delete_bot(hive: H, id: String) -> R<String> {
    vault::check_bot_id(&id)?;
    let v = hive.vault()?;
    let bot = vault::read_bot(&v, &id)?;
    if bot.profile.orchestrator {
        return Err("The Orchestrator can't be deleted: it's the bot that's always there.".into());
    }
    let running = hive.sessions.lock().remove(&id);
    if let Some(s) = running {
        s.kill();
    }
    let rel = vault::archive_bot(&v, &id)?;
    let _ = std::fs::remove_file(session::record_path(&v, &id));
    hive.status.lock().remove(&id);
    hive.emit("bots-changed", ());
    hive.push_feed("system", None, format!("Deleted {} {}", bot.profile.avatar, bot.profile.name), Some(format!("Its memory and reports were moved to {rel}")), None);
    Ok(rel)
}

#[tauri::command]
fn save_bot(hive: H, id: String, profile: vault::BotProfile, description: String, claude_md: Option<String>) -> R<vault::Bot> {
    vault::check_bot_id(&id)?;
    let v = hive.vault()?;
    let dir = v.join("Bots").join(&id);
    if !dir.join("Bot.md").exists() {
        return Err(format!("No bot {id}"));
    }
    // the name is only a display label: the folder (the bot's id, memory, sessions) keeps its original name
    let mut profile = profile;
    profile.name = profile.name.trim().to_string();
    if profile.name.is_empty() {
        profile.name = id.clone();
    }
    vault::check_name_free(&v, &profile.name, Some(&id))?;
    std::fs::write(dir.join("Bot.md"), vault::render_bot_md(&profile, &description)).map_err(|e| e.to_string())?;
    if let Some(md) = claude_md {
        std::fs::write(dir.join("CLAUDE.md"), md).map_err(|e| e.to_string())?;
    }
    hive.emit("bots-changed", ());
    vault::read_bot(&v, &id)
}

#[tauri::command]
fn create_bot(hive: H, profile: vault::BotProfile, description: String, claude_md: String) -> R<vault::Bot> {
    if !vault::valid_bot_name(&profile.name) {
        return Err(format!("Invalid bot name: {}", profile.name));
    }
    let v = hive.vault()?;
    if v.join("Bots").join(&profile.name).exists() {
        return Err(format!("A bot named {} already exists", profile.name));
    }
    vault::check_name_free(&v, &profile.name, None)?;
    let md = vault::render_bot_md(&profile, &description);
    vault::write_bot(&v, &profile.name, &md, &claude_md, false)?;
    hive.emit("bots-changed", ());
    hive.push_feed("system", Some(&profile.name), format!("{} {} joined the team", profile.avatar, profile.name), Some(profile.role.clone()), None);
    vault::read_bot(&v, &profile.name)
}

#[tauri::command]
fn starter_templates() -> Vec<(String, String)> {
    vault::STARTERS.iter().map(|(n, b, _)| (n.to_string(), b.to_string())).collect()
}

// ───────────────────────────── sessions ─────────────────────────────

#[tauri::command]
fn answer_prompt(hive: H, id: String, decision: serde_json::Value) -> R<()> {
    hooks::resolve_prompt(&hive, &id, decision)
}

#[tauri::command]
fn folder_info(path: String) -> session::FolderInfo {
    session::folder_info(&path)
}

#[tauri::command]
async fn start_bot(hive: H<'_>, id: String, opts: Option<session::StartOpts>) -> R<session::SessionInfo> {
    let h = hive.inner().clone();
    tauri::async_runtime::spawn_blocking(move || session::start_bot(&h, &id, opts.unwrap_or_default())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_resume(hive: H<'_>, session_id: String, cwd: String) -> R<session::SessionInfo> {
    let h = hive.inner().clone();
    tauri::async_runtime::spawn_blocking(move || session::start_resume(&h, &session_id, &cwd)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_teams(hive: H) -> R<Vec<vault::Team>> {
    Ok(vault::list_teams(&hive.vault()?))
}
#[tauri::command]
fn create_team(hive: H, name: String) -> R<vault::Team> {
    vault::create_team(&hive.vault()?, &name)
}
#[tauri::command]
fn save_team(hive: H, id: String, name: String, order: i64) -> R<vault::Team> {
    vault::save_team(&hive.vault()?, &id, &name, order)
}
#[tauri::command]
fn delete_team(hive: H, id: String) -> R<()> {
    vault::delete_team(&hive.vault()?, &id)
}

#[tauri::command]
async fn context_window(hive: H<'_>, bot: String, force: bool) -> R<usage::ContextWindow> {
    let h = hive.inner().clone();
    tauri::async_runtime::spawn_blocking(move || usage::context_window(&h, &bot, force)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn bot_sessions(hive: H, id: String) -> R<session::BotSessions> {
    Ok(session::bot_sessions(&hive.vault()?, &id))
}

#[tauri::command]
fn stop_session(hive: H, id: String) -> R<()> {
    session::stop(&hive, &id)
}

#[tauri::command]
fn kill_session(hive: H, id: String) -> R<()> {
    session::get(&hive, &id)?.kill();
    Ok(())
}

#[tauri::command]
fn write_pty(hive: H, id: String, data: String) -> R<()> {
    session::get(&hive, &id)?.write(data.as_bytes())
}

#[tauri::command]
fn resize_pty(hive: H, id: String, cols: u16, rows: u16) -> R<()> {
    session::get(&hive, &id)?.resize(cols, rows);
    Ok(())
}

#[tauri::command]
fn pty_snapshot(hive: H, id: String) -> R<String> {
    hive.sessions.lock().get(&id).map(|s| s.snapshot()).ok_or_else(|| "No session".into())
}

/// Explicit user action from the composer.
#[tauri::command]
fn send_prompt(hive: H, id: String, text: String) -> R<()> {
    session::send_prompt(&hive, &id, &text)
}

#[derive(Serialize)]
struct Transcript {
    session_id: Option<String>,
    path: Option<String>,
    lines: Vec<String>,
}

#[tauri::command]
async fn read_transcript(hive: H<'_>, bot: String) -> R<Transcript> {
    let v = hive.vault()?;
    let live = hive.sessions.lock().get(&bot).map(|s| s.session_id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let sid = live.or_else(|| session::read_record(&v, &bot).map(|r| r.session_id));
        let path = sid.as_ref().and_then(|s| session::find_transcript(s));
        Transcript { lines: path.as_ref().map(|p| session::read_lines(p)).unwrap_or_default(), session_id: sid, path: path.map(|p| p.to_string_lossy().to_string()) }
    })
    .await
    .map_err(|e| e.to_string())
}

// ───────────────────────────── vault ─────────────────────────────

#[tauri::command]
fn vault_tree(hive: H) -> R<Vec<vault::Entry>> {
    let v = hive.vault()?;
    Ok(vault::tree(&v, Path::new(""), 6))
}

#[tauri::command]
fn read_file(hive: H, path: String) -> R<String> {
    let p = vault::safe_join(&hive.vault()?, &path)?;
    let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
    if meta.len() > 5_000_000 {
        return Err("File is too large to open as text".into());
    }
    std::fs::read_to_string(p).map_err(|e| e.to_string())
}

#[tauri::command]
fn write_file(hive: H, path: String, content: String) -> R<()> {
    let p = vault::safe_join(&hive.vault()?, &path)?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn vault_abs(hive: H, path: String) -> R<String> {
    Ok(vault::safe_join(&hive.vault()?, &path)?.to_string_lossy().to_string())
}

/// Copies files (drag-and-drop or picker) into Files/ and returns their vault paths.
#[tauri::command]
fn import_files(hive: H, paths: Vec<String>) -> R<Vec<String>> {
    let v = hive.vault()?;
    let dest = v.join("Files");
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for p in paths {
        let src = PathBuf::from(&p);
        let Some(name) = src.file_name() else { continue };
        let mut target = dest.join(name);
        let mut n = 1;
        while target.exists() {
            let stem = src.file_stem().unwrap_or_default().to_string_lossy();
            let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            target = dest.join(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        std::fs::copy(&src, &target).map_err(|e| e.to_string())?;
        out.push(target.to_string_lossy().to_string());
    }
    Ok(out)
}

#[tauri::command]
fn list_reports(hive: H, bot: Option<String>) -> R<Vec<vault::Report>> {
    Ok(vault::list_reports(&hive.vault()?, bot.as_deref()))
}

// ───────────────────────────── schedules ─────────────────────────────

#[tauri::command]
fn list_schedules(hive: H) -> Vec<schedules::Schedule> {
    schedules::list(hive.vault().ok().as_deref())
}

#[tauri::command]
fn create_schedule(hive: H, bot: String, title: String, cron: String, kind: String, prompt: String) -> R<String> {
    let rel = schedules::create_record(&hive.vault()?, &bot, &title, &cron, &kind, &prompt)?;
    hive.push_feed("system", Some(&bot), format!("Schedule drafted: {title}"), Some(cron), Some(rel.clone()));
    Ok(rel)
}

#[tauri::command]
fn schedule_prompt(hive: H, bot: String, title: String, prompt: String) -> R<String> {
    Ok(schedules::prompt_template(&hive.vault()?, &bot, &title, &prompt))
}

// ───────────────────────────── git ─────────────────────────────

#[tauri::command]
async fn git_status(hive: H<'_>, cwd: String) -> R<git::Status> {
    let p = hive.env_path.clone();
    tauri::async_runtime::spawn_blocking(move || git::status(&cwd, &p)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_diff(hive: H<'_>, root: String, file: String, untracked: bool) -> R<String> {
    let p = hive.env_path.clone();
    tauri::async_runtime::spawn_blocking(move || git::diff(&root, &p, &file, untracked)).await.map_err(|e| e.to_string())?
}

/// GhostTeam bot for each Claude Code session id GhostTeam has started (current and earlier sessions).
fn bot_session_map(hive: &Hive) -> HashMap<String, String> {
    let mut bots = HashMap::new();
    if let Ok(v) = hive.vault() {
        for b in vault::list_bots(&v) {
            if let Some(r) = session::read_record(&v, &b.id) {
                for sid in r.history.iter().chain(std::iter::once(&r.session_id)) {
                    bots.insert(sid.clone(), b.id.clone());
                }
            }
        }
    }
    bots
}

/// Who changed each uncommitted file (a bot, another Claude session, or by hand). Read-only.
#[tauri::command]
async fn git_attribution(hive: H<'_>, root: String, files: Vec<String>) -> R<HashMap<String, Vec<attribution::Actor>>> {
    let p = hive.env_path.clone();
    let bots = bot_session_map(&hive);
    tauri::async_runtime::spawn_blocking(move || {
        let files: Vec<String> = files.into_iter().take(300).collect();
        let since = git::last_commit_ms(&root, &p, &files);
        let list: Vec<(String, i64, Option<i64>)> = files
            .into_iter()
            .zip(since)
            .map(|(f, s)| {
                let m = std::fs::metadata(Path::new(&root).join(&f)).and_then(|m| m.modified()).ok();
                let m = m.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
                (f, s, m)
            })
            .collect();
        attribution::attribute(&session::projects_dir(), &root, &list, &bots)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn git_action(hive: H<'_>, root: String, action: String, file: Option<String>, message: Option<String>) -> R<String> {
    let p = hive.env_path.clone();
    tauri::async_runtime::spawn_blocking(move || git::action(&root, &p, &action, file.as_deref(), message.as_deref())).await.map_err(|e| e.to_string())?
}

// ───────────────────────────── orchestrator ─────────────────────────────

#[tauri::command]
fn resolve_approval(hive: H, id: String, approve: bool, body: Option<String>) -> R<()> {
    orchestrator::resolve(hive.inner(), &id, approve, body)
}

#[tauri::command]
fn post_note(hive: H, text: String) {
    hive.push_feed("message", None, "You", Some(text), None);
}

// ───────────────────────────── Claude Code Manager ─────────────────────────────

#[derive(Serialize)]
struct CcIndex {
    sessions: Vec<index::SessionSummary>,
    cleanup_days: u32,
    took_ms: i64,
}

/// The projects folder of a profile the Manager is looking at: the app's own unless another known one is given.
/// `Some(dir)` in the result means it's another profile (read-only view: no bots, archive or ledger).
fn viewed_profile(profile: Option<String>) -> R<(PathBuf, bool)> {
    match profile.filter(|p| !p.is_empty()) {
        Some(p) => {
            let dir = env::known_profile(&p).ok_or("Unknown Claude Code profile")?;
            let other = dir.canonicalize().ok() != env::claude_home().canonicalize().ok();
            Ok((dir, other))
        }
        None => Ok((env::claude_home(), false)),
    }
}

#[tauri::command]
async fn cc_index(hive: H<'_>, profile: Option<String>) -> R<CcIndex> {
    let (profile_dir, other) = viewed_profile(profile)?;
    if other {
        // another profile, just for a look: its own history only
        return tauri::async_runtime::spawn_blocking(move || {
            let t = now_ms();
            let sessions = index::index(&profile_dir.join("projects"), &HashMap::new(), None);
            CcIndex { sessions, cleanup_days: index::cleanup_period_days(&profile_dir), took_ms: now_ms() - t }
        })
        .await
        .map_err(|e| e.to_string());
    }
    let mut bots: HashMap<String, String> = HashMap::new();
    if let Ok(v) = hive.vault() {
        if let Ok(rd) = std::fs::read_dir(v.join(".ghostteam/sessions")) {
            for e in rd.filter_map(|e| e.ok()) {
                let bot = e.path().file_stem().unwrap_or_default().to_string_lossy().to_string();
                if let Some(r) = session::read_record(&v, &bot) {
                    for sid in r.history.iter().chain(std::iter::once(&r.session_id)) {
                        bots.insert(sid.clone(), bot.clone());
                    }
                }
            }
        }
    }
    let vault = hive.vault().ok();
    tauri::async_runtime::spawn_blocking(move || {
        let t = now_ms();
        let archive = vault.as_ref().map(|v| v.join(".ghostteam/archive"));
        let mut sessions = index::index(&profile_dir.join("projects"), &bots, archive.as_deref());
        if let Some(v) = &vault {
            for s in sessions.iter_mut().filter(|s| !s.gone) {
                s.archived = archive_state(v, Path::new(&s.path));
            }
            // metrics outlive Claude Code's cleanup: kept in the vault, so they're backed up with it
            sessions = index::with_ledger(sessions, &v.join(".ghostteam/history.json"));
        }
        CcIndex { sessions, cleanup_days: index::cleanup_period_days(&profile_dir), took_ms: now_ms() - t }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cc_search(hive: H<'_>, query: String, profile: Option<String>) -> R<Vec<index::SearchHit>> {
    let (profile_dir, other) = viewed_profile(profile)?;
    let archive = if other { None } else { hive.vault().ok().map(|v| v.join(".ghostteam/archive")) };
    tauri::async_runtime::spawn_blocking(move || index::search(&profile_dir.join("projects"), &query, archive.as_deref())).await.map_err(|e| e.to_string())
}

/// A transcript in the app profile's Claude Code history.
fn ensure_cc_path(path: &str) -> R<PathBuf> {
    let p = PathBuf::from(path);
    if !p.starts_with(session::projects_dir()) || p.extension().map(|e| e != "jsonl").unwrap_or(true) || path.contains("..") {
        return Err("Not a Claude Code transcript".into());
    }
    Ok(p)
}
/// A transcript in any known profile's history (for reading only).
fn ensure_any_profile_path(path: &str) -> R<PathBuf> {
    let p = PathBuf::from(path);
    let ok = p.extension().map(|e| e == "jsonl").unwrap_or(false)
        && !path.contains("..")
        && env::find_profiles().iter().any(|pr| p.starts_with(Path::new(&pr.dir).join("projects")));
    if ok { Ok(p) } else { Err("Not a Claude Code transcript".into()) }
}
fn ensure_readable_transcript(hive: &Hive, path: &str) -> R<PathBuf> {
    if let Ok(p) = ensure_cc_path(path).or_else(|_| ensure_any_profile_path(path)) {
        return Ok(p);
    }
    let p = PathBuf::from(path);
    let archive = hive.vault()?.join(".ghostteam/archive");
    if p.starts_with(&archive) && p.extension().map(|e| e == "jsonl").unwrap_or(false) && !path.contains("..") {
        return Ok(p);
    }
    Err("Not a Claude Code transcript".into())
}

#[tauri::command]
async fn cc_read(hive: H<'_>, path: String) -> R<Vec<String>> {
    let p = ensure_readable_transcript(&hive, &path)?;
    tauri::async_runtime::spawn_blocking(move || session::read_lines(&p)).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn cc_export(hive: H, path: String, title: String) -> R<String> {
    let p = ensure_readable_transcript(&hive, &path)?;
    let v = hive.vault()?;
    let now = chrono::Local::now();
    let rel = format!("Archive/Sessions/{}/{}-{}.md", now.format("%Y/%m"), now.format("%Y-%m-%d"), schedules::slug(&title));
    let target = v.join(&rel);
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&target, index::to_markdown(&p, &title)).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// Copies (never moves) a raw transcript into .ghostteam/archive.
#[tauri::command]
fn cc_archive(hive: H, path: String) -> R<String> {
    let p = ensure_cc_path(&path)?;
    let v = hive.vault()?;
    let target = archive_target(&v, &p)?;
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    // copy, never move: Claude Code's own history is left untouched
    std::fs::copy(&p, &target).map_err(|e| e.to_string())?;
    // the session's companion folder (sub-agent threads, large tool results) goes with it
    let companion = p.with_extension("");
    if companion.is_dir() {
        copy_dir(&companion, &target.with_extension(""))?;
    }
    Ok(target.to_string_lossy().to_string())
}

fn archive_target(vault: &Path, p: &Path) -> R<PathBuf> {
    let rel = p.strip_prefix(session::projects_dir()).map_err(|e| e.to_string())?;
    Ok(vault.join(".ghostteam/archive").join(rel))
}

fn copy_dir(from: &Path, to: &Path) -> R<()> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(from).map_err(|e| e.to_string())?.filter_map(|e| e.ok()) {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else if src.is_file() {
            let same = std::fs::metadata(&dst).ok().map(|d| Some(d.len()) == std::fs::metadata(&src).ok().map(|m| m.len())).unwrap_or(false);
            if !same {
                std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// Is this transcript (and its sub-agent folder) fully copied into the vault archive?
fn archive_state(vault: &Path, p: &Path) -> Option<String> {
    let target = archive_target(vault, p).ok()?;
    let a = std::fs::metadata(&target).ok()?;
    let Ok(o) = std::fs::metadata(p) else {
        // Claude Code deleted the original: the archive copy is all there is
        return Some("yes".into());
    };
    let companion_ok = !p.with_extension("").is_dir() || target.with_extension("").is_dir();
    Some(if a.len() >= o.len() && companion_ok { "yes" } else { "stale" }.into())
}

// ───────────────────────────── watcher ─────────────────────────────

fn start_watcher(hive: Arc<Hive>) {
    use notify::{EventKind, RecursiveMode, Watcher};
    let Ok(vault) = hive.vault() else { return };
    let seen: Arc<Mutex<HashMap<PathBuf, i64>>> = Default::default();
    let last_emit = Arc::new(Mutex::new(0i64));
    let v2 = vault.clone();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if !matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)) {
            return;
        }
        let mut relevant = false;
        for p in &ev.paths {
            let Ok(rel) = p.strip_prefix(&v2) else { continue };
            let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
            if parts.first().map(|s| s.starts_with('.')).unwrap_or(true) {
                continue;
            }
            relevant = true;
            // Bots/<bot>/Reports/<file>.md → notification
            if parts.len() == 4 && parts[0] == "Bots" && (parts[2] == "Reports" || parts[2] == "Inbox") && parts[3].ends_with(".md") && matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                let now = now_ms();
                let mut s = seen.lock();
                let fresh = s.get(p).map(|t| now - *t > 60_000).unwrap_or(true);
                s.insert(p.clone(), now);
                drop(s);
                if fresh && parts[2] == "Reports" {
                    let hive = hive.clone();
                    let (bot, folder, name) = (parts[1].clone(), parts[2].clone(), parts[3].clone());
                    let v3 = v2.clone();
                    std::thread::spawn(move || {
                        // give the bot a moment to finish writing
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                        if let Some(r) = vault::read_report(&v3, &bot, &folder, &name) {
                            let summary = r.meta.get("summary").and_then(|s| s.as_str()).unwrap_or(&r.excerpt).chars().take(200).collect::<String>();
                            hive.notify(&format!("📄 {bot}: new report"), &summary);
                            hive.push_feed("report", Some(&bot), format!("New report: {name}"), Some(summary), Some(r.path.clone()));
                            hive.emit("report", r);
                        }
                    });
                }
            }
        }
        if relevant {
            let now = now_ms();
            let mut l = last_emit.lock();
            if now - *l > 400 {
                *l = now;
                hive.emit("vault-changed", ());
            }
        }
    });
    if let Ok(mut w) = watcher {
        let _ = w.watch(&vault, RecursiveMode::Recursive);
        *WATCHER.lock() = Some(w);
    }
}

// ───────────────────────────── entry ─────────────────────────────

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let hive = Arc::new(Hive::new(app.handle().clone()));
            hooks::start_server(hive.clone());
            files::scope_assets(&hive);
            start_watcher(hive.clone());
            tts::stop_leftovers();
            app.manage(hive);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state, env_check, claude_installs, set_claude_bin, claude_profiles, set_claude_profile, voice_status, voice_download, voice_start, voice_stop, open_mic_settings, tts_status, tts_install, tts_prepare, tts_speak, tts_remove, set_spoken_bots, limits_state, set_auto_continue, set_vault, set_ntfy, test_notification,
            list_bots, save_bot, create_bot, delete_bot, starter_templates,
            fs_list, fs_read, files::open_path, open_with, list_editors, git_attribution, focus_chrome_tab, usage_state, usage_probe, usage_set_limits, folder_info, answer_prompt, start_bot, start_resume, stop_session, kill_session, write_pty, resize_pty, pty_snapshot, send_prompt, read_transcript,
            vault_tree, read_file, write_file, vault_abs, import_files, list_reports,
            list_schedules, create_schedule, schedule_prompt,
            git_status, git_diff, git_action,
            resolve_approval, post_note,
            cc_index, cc_search, cc_read, cc_export, cc_archive, bot_sessions, context_window, list_teams, create_team, save_team, delete_team
        ])
        .build(tauri::generate_context!())
        .expect("error while building GhostTeam")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // stop every bot session cleanly when the app quits
                if let Some(h) = app.try_state::<Arc<Hive>>() {
                    for s in h.sessions.lock().values() {
                        s.kill();
                    }
                }
                tts::stop_all();
            }
        });
}
