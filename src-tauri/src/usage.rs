//! Plan usage (the 5-hour "current session" and weekly limits) and live session stats.
//!
//! Claude Code passes them to its status line command. Each GhostTeam session's status line is
//! `hive statusline`, which forwards the JSON here and then prints your own status line (from
//! ~/.claude/settings.json) if you have one. No credentials are read and nothing calls Anthropic.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::state::{now_ms, Hive};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Limit {
    pub used_percentage: f64,
    /// unix seconds
    pub resets_at: Option<i64>,
    /// as Claude Code's /usage words it, e.g. "Dec 2 at 7:59am (America/Toronto)"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_text: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Limits {
    pub five_hour: Option<Limit>,
    pub seven_day: Option<Limit>,
    /// any other windows Claude Code reports (e.g. per-model weekly limits)
    #[serde(default)]
    pub other: HashMap<String, Limit>,
    pub updated: i64,
    pub from: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionStat {
    pub bot: String,
    pub session_id: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub cost_usd: f64,
    pub duration_ms: i64,
    pub api_duration_ms: i64,
    pub lines_added: i64,
    pub lines_removed: i64,
    pub context_used_pct: Option<f64>,
    pub context_tokens: Option<i64>,
    pub context_size: Option<i64>,
    pub cache_warm: Option<bool>,
    /// unix seconds
    pub cache_expires_at: Option<i64>,
    pub cache_hit_ratio: Option<f64>,
    pub updated: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    pub limits: Option<Limits>,
    pub sessions: HashMap<String, SessionStat>,
}

fn limit(v: &Value) -> Option<Limit> {
    Some(Limit { used_percentage: v.get("used_percentage")?.as_f64()?, resets_at: v.get("resets_at").and_then(Value::as_i64), resets_text: None })
}

/// Called by the hook server with `{ bot, event: <status line JSON> }`.
pub fn record(hive: &Hive, v: &Value) {
    let bot = v["bot"].as_str().unwrap_or("").to_string();
    let e = &v["event"];
    let now = now_ms();
    let mut u = hive.usage.lock();
    let mut limits_changed = false;
    if let Some(rl) = e.get("rate_limits").and_then(Value::as_object) {
        let mut l = Limits { updated: now, from: bot.clone(), ..Default::default() };
        for (k, w) in rl {
            match (k.as_str(), limit(w)) {
                ("five_hour", Some(x)) => l.five_hour = Some(x),
                ("seven_day", Some(x)) => l.seven_day = Some(x),
                (_, Some(x)) => {
                    l.other.insert(k.clone(), x);
                }
                _ => {}
            }
        }
        if l.five_hour.is_some() || l.seven_day.is_some() || !l.other.is_empty() {
            limits_changed = true;
            u.limits = Some(l);
        }
    }
    let cw = &e["context_window"];
    let cost = &e["cost"];
    let cache = &e["prompt_cache"];
    let ctx_tokens = cw["current_usage"].as_object().map(|c| c.values().filter_map(Value::as_i64).sum::<i64>() - cw["current_usage"]["output_tokens"].as_i64().unwrap_or(0));
    u.sessions.insert(bot.clone(), SessionStat {
        bot: bot.clone(),
        session_id: e["session_id"].as_str().unwrap_or("").to_string(),
        model: e["model"]["display_name"].as_str().map(str::to_string),
        effort: e["effort"]["level"].as_str().map(str::to_string),
        cost_usd: cost["total_cost_usd"].as_f64().unwrap_or(0.0),
        duration_ms: cost["total_duration_ms"].as_i64().unwrap_or(0),
        api_duration_ms: cost["total_api_duration_ms"].as_i64().unwrap_or(0),
        lines_added: cost["total_lines_added"].as_i64().unwrap_or(0),
        lines_removed: cost["total_lines_removed"].as_i64().unwrap_or(0),
        context_used_pct: cw["used_percentage"].as_f64(),
        context_tokens: ctx_tokens,
        context_size: cw["context_window_size"].as_i64(),
        cache_warm: cache["warm"].as_bool(),
        cache_expires_at: cache["expires_at"].as_i64(),
        cache_hit_ratio: cache["hit_ratio"].as_f64(),
        updated: now,
    });
    let snapshot = u.clone();
    drop(u);
    if limits_changed {
        persist(hive, &snapshot);
    }
    hive.emit("usage", &snapshot);
}

fn persist(hive: &Hive, u: &Usage) {
    if let (Ok(vault), Some(l)) = (hive.vault(), &u.limits) {
        let _ = std::fs::write(vault.join(".ghostteam").join("usage.json"), serde_json::to_string_pretty(l).unwrap_or_default());
    }
}

/// Limits read by the UI from a `/usage` check.
pub fn set_limits(hive: &Hive, mut l: Limits) {
    l.updated = now_ms();
    l.from = "check".into();
    let snapshot = {
        let mut u = hive.usage.lock();
        u.limits = Some(l);
        u.clone()
    };
    persist(hive, &snapshot);
    hive.emit("usage", &snapshot);
}

/// How full a conversation can get before Claude Code compacts it, as this machine is set up
/// (`/autocompact`, settings, env, or Claude Code's automatic choice for the model).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ContextWindow {
    pub model: String,
    /// tokens: the auto-compact window
    pub window: u64,
    /// Claude Code compacts this many tokens before the window is reached
    pub buffer: Option<u64>,
    /// set explicitly (`/autocompact`, settings or env) rather than Claude Code's automatic choice
    pub explicit: bool,
    pub checked: i64,
}

/// "400k" → 400000, "1M" → 1000000, "38.1k" → 38100, "200000" → 200000
fn tokens(s: &str) -> Option<u64> {
    let s = s.trim().trim_end_matches(|c: char| c == ',' || c == ')');
    let (num, mul) = match s.chars().last()? {
        'k' | 'K' => (&s[..s.len() - 1], 1_000.0),
        'm' | 'M' => (&s[..s.len() - 1], 1_000_000.0),
        _ => (s, 1.0),
    };
    let n: f64 = num.parse().ok()?;
    Some((n * mul).round() as u64)
}

/// Reads `/context`'s screen: "38.1k/400k tokens (10%)", "Autocompact buffer: 33k (8%)", and
/// "Auto-compact window: auto (400k tokens)" (Claude Code's choice) or "Auto-compact window: 500k tokens" (set).
pub fn parse_context(screen: &str) -> Option<(u64, Option<u64>, bool)> {
    let t = plain(screen);
    let i = t.find(" tokens (")?;
    let pair = t[..i].split_whitespace().last()?;
    let (_, w) = pair.split_once('/')?;
    let window = tokens(w)?;
    let buffer = t.find("Autocompact buffer:").and_then(|j| t[j + 19..].split_whitespace().next()).and_then(tokens);
    let explicit = t.find("Auto-compact window:").map(|j| !t[j + 20..].trim_start().starts_with("auto")).unwrap_or(false);
    Some((window, buffer, explicit))
}

static WINDOWS: parking_lot::Mutex<Option<HashMap<String, ContextWindow>>> = parking_lot::Mutex::new(None);

/// The auto-compact window for a bot's model, read with Claude Code's own `/context` in a hidden session.
/// Cached for a few hours per model and folder (project settings can change it); `force` re-checks.
pub fn context_window(hive: &Hive, bot: &str, force: bool) -> Result<ContextWindow, String> {
    let claude = hive.claude_bin.clone().ok_or("Claude Code CLI not found")?;
    let vault = hive.vault()?;
    let b = crate::vault::read_bot(&vault, bot)?;
    let model = b.profile.model.clone().filter(|m| !m.is_empty() && m != "default").unwrap_or_default();
    let cwd = b.resolved_cwd.clone();
    if !std::path::Path::new(&cwd).is_dir() {
        return Err(format!("The working folder {cwd} doesn't exist."));
    }
    let key = format!("{model}|{cwd}");
    if !force {
        if let Some(w) = WINDOWS.lock().as_ref().and_then(|m| m.get(&key)).filter(|w| now_ms() - w.checked < 6 * 3600 * 1000) {
            return Ok(w.clone());
        }
    }
    let args: Vec<String> = if model.is_empty() { vec![] } else { vec!["--model".into(), model.clone()] };
    let raw = run_slash(&claude, &cwd, &hive.env_path, &args, "/context", &|t| t.contains(" tokens ("), "Claude Code's /context didn't show the context window.")?;
    let (window, buffer, explicit) = parse_context(&raw).ok_or("Couldn't read Claude Code's /context output.")?;
    let w = ContextWindow { model: if model.is_empty() { "default".into() } else { model }, window, buffer, explicit, checked: now_ms() };
    WINDOWS.lock().get_or_insert_with(HashMap::new).insert(key, w.clone());
    Ok(w)
}

/// "Check now": opens a throwaway interactive Claude Code session in a hidden terminal, runs its
/// `/usage` command (no model call, no transcript), and returns what it drew for the UI to read.
pub fn probe(hive: &Hive) -> Result<String, String> {
    let claude = hive.claude_bin.clone().ok_or("Claude Code CLI not found")?;
    let vault = hive.vault()?;
    // a folder Claude Code already trusts (a bot's), so no safety prompt
    let cwd = crate::vault::list_bots(&vault).into_iter().find(|b| b.has_session).map(|b| b.resolved_cwd).filter(|d| std::path::Path::new(d).is_dir()).unwrap_or_else(|| vault.to_string_lossy().to_string());
    probe_at(&claude, &cwd, &hive.env_path)
}

pub fn probe_at(claude: &str, cwd: &str, env_path: &str) -> Result<String, String> {
    run_slash(claude, cwd, env_path, &[], "/usage", &|t| t.contains("% used"), "Claude Code's /usage didn't show your limits (are you signed in with a Claude plan?)")
}

/// Opens a throwaway interactive Claude Code session in a hidden terminal, runs one local slash command
/// (no model call, no transcript) and returns the raw screen output once `done` matches and the screen settles.
pub fn run_slash(claude: &str, cwd: &str, env_path: &str, args: &[String], command: &str, done: &dyn Fn(&str) -> bool, missing: &str) -> Result<String, String> {
    use portable_pty::{native_pty_system, CommandBuilder, PtySize};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    let pair = native_pty_system().openpty(PtySize { rows: 60, cols: 100, pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(&claude);
    cmd.args(args);
    cmd.cwd(&cwd);
    crate::session::scrub_env(&mut cmd);
    cmd.env("PATH", env_path);
    cmd.env("TERM", "xterm-256color");
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let mut writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    {
        let buf = buf.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 16384];
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                buf.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
    }
    let text = |b: &Arc<Mutex<Vec<u8>>>| String::from_utf8_lossy(&b.lock().unwrap()).to_string();
    let plain_from = |b: &Arc<Mutex<Vec<u8>>>, from: usize| plain(&String::from_utf8_lossy(&b.lock().unwrap()[from..]));
    let len = |b: &Arc<Mutex<Vec<u8>>>| b.lock().unwrap().len();
    // wait for the input box to settle
    let start = Instant::now();
    let (mut last, mut quiet) = (0, Instant::now());
    let result = loop {
        std::thread::sleep(Duration::from_millis(150));
        let t = plain_from(&buf, 0);
        if t.contains("Quick safety check") || t.contains("Do you trust the files") {
            break Err("Claude Code is asking whether to trust a folder. Start any bot once, then try again.".to_string());
        }
        let n = len(&buf);
        if n != last {
            (last, quiet) = (n, Instant::now());
        } else if n > 0 && quiet.elapsed() > Duration::from_millis(1200) {
            break Ok(());
        }
        if start.elapsed() > Duration::from_secs(25) {
            break Err("Claude Code took too long to start".to_string());
        }
    };
    let result = result.and_then(|_| {
        let mark = len(&buf);
        writer.write_all(command.as_bytes()).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(500));
        writer.write_all(b"\r").map_err(|e| e.to_string())?;
        let t0 = Instant::now();
        let (mut last, mut quiet) = (0, Instant::now());
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let n = len(&buf);
            let fresh = plain_from(&buf, mark);
            if n != last {
                (last, quiet) = (n, Instant::now());
            } else if done(&fresh) && quiet.elapsed() > Duration::from_millis(900) {
                return Ok(text(&buf));
            }
            if t0.elapsed() > Duration::from_secs(15) {
                return if done(&fresh) { Ok(text(&buf)) } else { Err(missing.to_string()) };
            }
        }
    });
    let _ = writer.write_all(b"\x1b");
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// Current usage; plan limits survive restarts (last value seen, with its timestamp).
pub fn current(hive: &Hive) -> Usage {
    let mut u = hive.usage.lock().clone();
    if u.limits.is_none() {
        if let Ok(vault) = hive.vault() {
            u.limits = std::fs::read_to_string(vault.join(".ghostteam").join("usage.json")).ok().and_then(|s| serde_json::from_str(&s).ok());
        }
    }
    u
}

pub fn forget_session(hive: &Hive, bot: &str) {
    hive.usage.lock().sessions.remove(bot);
}

/// Terminal output as plain text: escape sequences (incl. the cursor moves Claude Code uses
/// instead of spaces) become a single space.
fn plain(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            match it.next() {
                Some('[') => {
                    while let Some(&n) = it.peek() {
                        it.next();
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(n) = it.next() {
                        if n == '\x07' || (n == '\x1b' && it.peek() == Some(&'\\')) {
                            break;
                        }
                    }
                }
                _ => {}
            }
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `hive statusline`: Claude Code's status line command inside GhostTeam sessions.
pub fn run_statusline() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if let (Ok(port), Ok(token)) = (crate::state::env_var("PORT"), crate::state::env_var("TOKEN")) {
        if let Ok(event) = serde_json::from_str::<Value>(&input) {
            let body = serde_json::json!({ "event": event }).to_string();
            let _ = crate::hooks::post(&port, &token, "/statusline", &body, Duration::from_millis(400));
        }
    }
    // Your own status line still shows in the console
    if let Some(cmd) = user_statusline() {
        let child = std::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" })
            .args(if cfg!(windows) { ["/C", cmd.as_str()] } else { ["-c", cmd.as_str()] })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn();
        if let Ok(mut c) = child {
            if let Some(mut si) = c.stdin.take() {
                let _ = si.write_all(input.as_bytes());
            }
            if let Ok(out) = c.wait_with_output() {
                let _ = std::io::stdout().write_all(&out.stdout);
                return;
            }
        }
    }
    print!("{}", default_line(&input));
}

fn user_statusline() -> Option<String> {
    let home = dirs::home_dir()?;
    let s = std::fs::read_to_string(home.join(".claude").join("settings.json")).ok()?;
    let v: Value = serde_json::from_str(&s).ok()?;
    let c = v["statusLine"]["command"].as_str()?.trim().to_string();
    (!c.is_empty() && !c.contains(" statusline")).then_some(c)
}

fn default_line(input: &str) -> String {
    let e: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let mut parts = vec![];
    if let Some(m) = e["model"]["display_name"].as_str() {
        parts.push(m.to_string());
    }
    if let Some(p) = e["context_window"]["used_percentage"].as_f64() {
        parts.push(format!("ctx {p:.0}%"));
    }
    if let Some(p) = e["rate_limits"]["five_hour"]["used_percentage"].as_f64() {
        parts.push(format!("session {p:.0}%"));
    }
    if let Some(p) = e["rate_limits"]["seven_day"]["used_percentage"].as_f64() {
        parts.push(format!("week {p:.0}%"));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// cargo test probe_real -- --ignored --nocapture   (runs the real Claude Code)
    #[test]
    #[ignore]
    fn probe_real() {
        let cwd = std::env::var("PROBE_CWD").unwrap();
        let t = std::time::Instant::now();
        let r = probe_at("claude", &cwd, &std::env::var("PATH").unwrap());
        eprintln!("took {:?}", t.elapsed());
        let out = r.unwrap();
        eprintln!("{} bytes, has % used: {}", out.len(), out.contains("% used"));
        if let Ok(p) = std::env::var("PROBE_OUT") {
            std::fs::write(p, &out).unwrap();
        }
    }

    #[test]
    #[ignore]
    fn context_real() {
        // PROBE_CWD=<trusted folder> cargo test --lib context_real -- --ignored --nocapture
        let Ok(cwd) = std::env::var("PROBE_CWD") else { return };
        let path = std::env::var("PATH").unwrap_or_default();
        for model in ["opus", "haiku"] {
            let raw = run_slash("claude", &cwd, &path, &["--model".into(), model.into()], "/context", &|t| t.contains(" tokens ("), "missing").unwrap();
            eprintln!("REAL {model}: {:?}", parse_context(&raw));
        }
    }

    #[test]
    fn reads_context_screen() {
        let auto = "\x1b[2m⛶ ⛶\x1b[0m 38.1k/400k tokens (10%)\r\n Estimated tokens by category\r\n ⛝ Autocompact buffer: 33k (8%)\r\n Auto-compact window: auto (400k tokens)";
        assert_eq!(parse_context(auto), Some((400_000, Some(33_000), false)));
        let set = "⛶ 38.1k/500k\x1b[3Gtokens (8%) ⛝ Autocompact buffer: 33k (7%) Auto-compact window: 500k tokens";
        assert_eq!(parse_context(set), Some((500_000, Some(33_000), true)));
        assert_eq!(parse_context("12k/1M tokens (1%)"), Some((1_000_000, None, false)));
        assert_eq!(parse_context("nothing here"), None);
    }

    #[test]
    fn plain_turns_cursor_moves_into_spaces() {
        assert_eq!(plain("12%\x1b[52Gused \x1b[1mQuick\x1b[8Gsafety\x1b[22m"), "12% used Quick safety ");
    }

    #[test]
    fn default_line_reads_limits() {
        let j = r#"{"model":{"display_name":"Haiku 5.5"},"context_window":{"used_percentage":4},"rate_limits":{"five_hour":{"used_percentage":9,"resets_at":1},"seven_day":{"used_percentage":98}}}"#;
        assert_eq!(default_line(j), "Haiku 5.5 · ctx 4% · session 9% · week 98%");
    }
}
