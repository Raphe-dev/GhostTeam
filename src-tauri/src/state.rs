//! Shared application state.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::session::Session;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    pub vault: Option<String>,
    #[serde(default)]
    pub ntfy_topic: Option<String>,
    /// The `claude` binary picked in onboarding when several are installed (else the first on PATH).
    #[serde(default)]
    pub claude_bin: Option<String>,
    /// The Claude Code profile (config folder) bots use; unset = the default `~/.claude`.
    #[serde(default)]
    pub claude_config_dir: Option<String>,
    /// carry on by itself when a usage limit resets (unset = on)
    #[serde(default)]
    pub auto_continue: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotStatus {
    pub bot: String,
    /// stopped | starting | idle | working | needs_you
    pub status: String,
    pub detail: Option<String>,
    pub tool: Option<String>,
    pub since: i64,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedItem {
    pub id: String,
    pub ts: i64,
    /// update | approval | status | report | message | system
    pub kind: String,
    pub bot: Option<String>,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub ts: i64,
    /// start_bot | send_message | create_bot
    pub kind: String,
    pub from: String,
    pub bot: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub extra: serde_json::Value,
    /// pending | approved | denied
    pub status: String,
}

/// A permission request or question from a bot, waiting for the user to answer in GhostTeam's chat.
#[derive(Serialize, Clone)]
pub struct Prompt {
    pub id: String,
    pub bot: String,
    pub tool: String,
    pub input: serde_json::Value,
    pub summary: Option<String>,
    /// Claude Code's own "always allow" rule suggestions for this request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestions: Option<serde_json::Value>,
    pub ts: i64,
}

pub struct Hive {
    pub app: AppHandle,
    pub config: RwLock<Config>,
    pub sessions: Mutex<HashMap<String, Arc<Session>>>,
    pub status: Mutex<HashMap<String, BotStatus>>,
    pub approvals: Mutex<Vec<Approval>>,
    pub feed: Mutex<Vec<FeedItem>>,
    pub hook_port: RwLock<u16>,
    pub hook_token: String,
    /// per-bot tokens (token → bot): the receiver derives *who* is calling from the token, not the body
    pub bot_tokens: Mutex<HashMap<String, String>>,
    pub env_path: String,
    pub claude_bin: RwLock<Option<String>>,
    pub prompts: Mutex<Vec<(Prompt, std::sync::mpsc::Sender<serde_json::Value>)>>,
    /// plan limits + per-bot session stats, as reported by Claude Code's status line
    pub usage: Mutex<crate::usage::Usage>,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Bundle identifier; also the name of the config and data folders.
pub const APP_ID: &str = "app.ghostteam.desktop";
/// Folder names from before the rename to GhostTeam, migrated on first run.
const OLD_APP_ID: &str = "dev.hive.app";

/// `GHOSTTEAM_<name>`, falling back to the pre-rename `HIVE_<name>` (sessions started by an older build).
pub fn env_var(name: &str) -> Result<String, std::env::VarError> {
    std::env::var(format!("GHOSTTEAM_{name}")).or_else(|_| std::env::var(format!("HIVE_{name}")))
}

/// Copy an old app folder to its new name once (the old one is left in place).
fn migrate_dir(base: PathBuf) -> PathBuf {
    let new = base.join(APP_ID);
    let old = base.join(OLD_APP_ID);
    if !new.exists() && old.is_dir() {
        let _ = copy_tree(&old, &new);
    }
    new
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &dest)?;
        } else {
            std::fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// The vault's app folder is `.ghostteam/`; a vault made before the rename has `.hive/`, which is renamed once.
pub fn migrate_vault_meta(vault: &std::path::Path) {
    let new = vault.join(".ghostteam");
    let old = vault.join(".hive");
    if !new.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &new);
    }
}

pub fn config_path() -> PathBuf {
    migrate_dir(dirs::config_dir().unwrap_or_else(std::env::temp_dir)).join("config.json")
}

pub fn data_dir() -> PathBuf {
    let d = migrate_dir(dirs::data_dir().unwrap_or_else(std::env::temp_dir));
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Hive {
    /// The hook/MCP token handed to one bot's session (stable for the app's lifetime).
    pub fn token_for(&self, bot: &str) -> String {
        let mut m = self.bot_tokens.lock();
        if let Some((t, _)) = m.iter().find(|(_, b)| b.as_str() == bot) {
            return t.clone();
        }
        let t = uuid::Uuid::new_v4().simple().to_string();
        m.insert(t.clone(), bot.to_string());
        t
    }
    pub fn bot_for_token(&self, token: &str) -> Option<String> {
        self.bot_tokens.lock().get(token).cloned()
    }

    pub fn new(app: AppHandle) -> Self {
        let config: Config = std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if let Some(d) = config.claude_config_dir.as_deref().filter(|d| std::path::Path::new(d).is_dir()) {
            crate::env::set_claude_home(Some(d.into()));
        }
        let env_path = crate::env::login_path();
        let claude_bin = config
            .claude_bin
            .clone()
            .filter(|p| std::path::Path::new(p).is_file())
            .or_else(|| crate::env::find_claude(&env_path));
        let hive = Hive {
            app,
            config: RwLock::new(config),
            sessions: Mutex::new(HashMap::new()),
            status: Mutex::new(HashMap::new()),
            approvals: Mutex::new(Vec::new()),
            feed: Mutex::new(Vec::new()),
            hook_port: RwLock::new(0),
            hook_token: uuid::Uuid::new_v4().simple().to_string(),
            usage: Mutex::new(crate::usage::Usage::default()),
            bot_tokens: Mutex::new(HashMap::new()),
            env_path,
            claude_bin: RwLock::new(claude_bin),
            prompts: Mutex::new(Vec::new()),
        };
        hive.load_feed();
        hive
    }

    pub fn vault(&self) -> Result<PathBuf, String> {
        self.config
            .read()
            .vault
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .inspect(|p| migrate_vault_meta(p))
            .ok_or_else(|| "No vault configured".to_string())
    }

    pub fn save_config(&self) -> Result<(), String> {
        let p = config_path();
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&p, serde_json::to_string_pretty(&*self.config.read()).unwrap()).map_err(|e| e.to_string())
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        let _ = self.app.emit(event, payload);
    }

    pub fn set_status(&self, bot: &str, status: &str, detail: Option<String>, tool: Option<String>) {
        // a turn that ended on a usage limit stays "limited" (its Stop hook says idle)
        let (status, detail) = match crate::limits::text_of(bot) {
            Some(t) if status == "idle" => ("limited", Some(t)),
            _ => (status, detail),
        };
        let mut map = self.status.lock();
        let prev = map.get(bot).cloned();
        let since = match &prev {
            Some(p) if p.status == status => p.since,
            _ => now_ms(),
        };
        let session_id = self.sessions.lock().get(bot).map(|s| s.session_id.clone()).or(prev.and_then(|p| p.session_id));
        let st = BotStatus { bot: bot.to_string(), status: status.to_string(), detail, tool, since, session_id };
        map.insert(bot.to_string(), st.clone());
        drop(map);
        self.emit("bot-status", st);
    }

    pub fn window_focused(&self) -> bool {
        self.app
            .get_webview_window("main")
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false)
    }

    pub fn notify(&self, title: &str, body: &str) {
        if !self.window_focused() {
            let _ = self.app.notification().builder().title(title).body(body).show();
        }
        if let Some(topic) = self.config.read().ntfy_topic.clone().filter(|t| !t.trim().is_empty()) {
            let (title, body) = (title.to_string(), body.to_string());
            std::thread::spawn(move || crate::env::ntfy(&topic, &title, &body));
        }
    }

    /// A bot finished or needs you: notification + Dock bounce, unless the bot's
    /// "notify" setting is off (it's on by default).
    pub fn notify_bot(&self, bot: &str, title: &str, body: &str) {
        let on = self
            .vault()
            .ok()
            .and_then(|v| crate::vault::list_bots(&v).into_iter().find(|b| b.id == bot))
            .map(|b| b.profile.extra.get("notify").and_then(|v| v.as_bool()) != Some(false))
            .unwrap_or(true);
        if !on {
            return;
        }
        self.notify(title, body);
        if !self.window_focused() {
            if let Some(w) = self.app.get_webview_window("main") {
                // one bounce of the Dock icon (Windows: flashes the taskbar button)
                let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
            }
        }
    }

    fn feed_path(&self) -> Option<PathBuf> {
        self.vault().ok().map(|v| v.join(".ghostteam").join("feed.jsonl"))
    }

    pub fn load_feed(&self) {
        let mut feed = self.feed.lock();
        feed.clear();
        if let Some(p) = self.feed_path() {
            if let Ok(s) = std::fs::read_to_string(p) {
                let items: Vec<FeedItem> = s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
                let skip = items.len().saturating_sub(400);
                feed.extend(items.into_iter().skip(skip));
            }
        }
        let mut approvals = self.approvals.lock();
        approvals.clear();
        if let Ok(v) = self.vault() {
            if let Ok(s) = std::fs::read_to_string(v.join(".ghostteam").join("approvals.json")) {
                if let Ok(a) = serde_json::from_str::<Vec<Approval>>(&s) {
                    approvals.extend(a);
                }
            }
        }
    }

    pub fn save_approvals(&self) {
        if let Ok(v) = self.vault() {
            let a = self.approvals.lock().clone();
            let _ = std::fs::write(v.join(".ghostteam").join("approvals.json"), serde_json::to_string_pretty(&a).unwrap());
        }
    }

    pub fn push_feed(&self, kind: &str, bot: Option<&str>, title: impl Into<String>, body: Option<String>, link: Option<String>) {
        let item = FeedItem {
            id: uuid::Uuid::new_v4().to_string(),
            ts: now_ms(),
            kind: kind.to_string(),
            bot: bot.map(|b| b.to_string()),
            title: title.into(),
            body,
            link,
        };
        if let Some(p) = self.feed_path() {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = writeln!(f, "{}", serde_json::to_string(&item).unwrap());
            }
        }
        {
            let mut feed = self.feed.lock();
            feed.push(item.clone());
            if feed.len() > 600 {
                let n = feed.len() - 400;
                feed.drain(0..n);
            }
        }
        self.emit("feed", item);
    }
}
