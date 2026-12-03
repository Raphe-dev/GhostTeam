//! Hook receiver: a token-protected HTTP endpoint on 127.0.0.1.
//! Claude Code hooks run `<hive> hook`, which forwards the hook JSON here.
//! Hooks are observational, with one exception: `PermissionRequest` waits for the user to answer
//! in GhostTeam's chat (Allow / Deny / question options). The answer always comes from a user click; if
//! GhostTeam isn't reachable or the user picks "answer in terminal", the hook prints nothing and Claude
//! Code shows its normal prompt in the terminal.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::state::Hive;

#[derive(Serialize, Clone)]
struct HookEvent {
    bot: String,
    event: String,
    tool: Option<String>,
    input: Option<Value>,
    response: Option<Value>,
    message: Option<String>,
    ts: i64,
}

/// The header carrying a bot's token, sent by `post` and checked by the server: one name for both,
/// so the client and server can't drift apart again.
pub const TOKEN_HEADER: &str = "x-ghostteam-token";
/// Sent by sessions started from builds made before the rename (still accepted).
const LEGACY_TOKEN_HEADER: &str = "x-hive-token";

fn request_token(headers: &[tiny_http::Header]) -> Option<String> {
    headers
        .iter()
        .find(|h| h.field.equiv(TOKEN_HEADER) || h.field.equiv(LEGACY_TOKEN_HEADER))
        .map(|h| h.value.as_str().to_string())
}

pub fn start_server(hive: Arc<Hive>) {
    let server = match tiny_http::Server::http("127.0.0.1:0") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("hive: hook server failed: {e}");
            return;
        }
    };
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    *hive.hook_port.write() = port;
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            // Each bot has its own token; the caller's identity comes from it, never from the body,
            // so one bot can't post hooks or call orchestrator tools as another.
            let token = request_token(req.headers());
            let Some(caller) = token.as_deref().and_then(|t| hive.bot_for_token(t)) else {
                let _ = req.respond(tiny_http::Response::from_string("forbidden").with_status_code(403));
                continue;
            };
            let mut body = String::new();
            let _ = req.as_reader().take(4_000_000).read_to_string(&mut body);
            let url = req.url().to_string();
            let hive = hive.clone();
            // respond on a worker so slow MCP handlers never block hooks
            std::thread::spawn(move || {
                let mut v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                if let Some(o) = v.as_object_mut() {
                    o.insert("bot".into(), Value::String(caller));
                }
                let out = match url.as_str() {
                    "/hook" if v["event"]["hook_event_name"] == "PermissionRequest" => handle_permission(&hive, &v),
                    "/statusline" => {
                        crate::usage::record(&hive, &v);
                        "{}".to_string()
                    }
                    "/hook" => {
                        handle_hook(&hive, &v);
                        spoken_context(&v).unwrap_or_else(|| "{}".to_string())
                    }
                    "/mcp" => serde_json::to_string(&crate::orchestrator::handle_tool(&hive, &v)).unwrap(),
                    _ => "{}".to_string(),
                };
                // one plain Content-Length body: chunked framing could split a multi-byte character
                let _ = req.respond(tiny_http::Response::from_string(out).with_chunked_threshold(usize::MAX));
            });
        }
    });
}

// ── voice mode: replies written to be heard ──

fn spoken_bots() -> &'static parking_lot::Mutex<std::collections::HashSet<String>> {
    static S: std::sync::OnceLock<parking_lot::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// The bots whose replies are read aloud right now (and should be written for listening).
pub fn set_spoken_bots(bots: Vec<String>) {
    *spoken_bots().lock() = bots.into_iter().collect();
}

pub const SPOKEN_STYLE: &str = "GhostTeam voice is on: the user will HEAR your reply, read aloud by a text-to-speech voice, \
rather than read it. Write it to be spoken, like talking to a colleague: \
lead with the answer, then short, plain, conversational sentences; \
no markdown at all (no headings, bullets, numbered lists, tables, bold or emoji); \
don't spell out file paths, URLs, hashes, commands or code, describe them instead (\"the login middleware\", \"the test file\"); \
say numbers the way people do (\"about two thirds\", \"three hundred tests\"). \
Keep the spoken part brief, roughly under 120 words, unless they ask for more. \
If something has to be seen rather than heard (code, a command, a long list), add it at the very end, after a line that is just ---: \
the voice stops at that line and the chat still shows it. \
This only shapes your final reply's style; do the work as usual.";

/// For `UserPromptSubmit` from a bot in voice mode: the note that shapes its reply (seen by the bot, not shown in the chat).
fn spoken_context(v: &Value) -> Option<String> {
    if v["event"]["hook_event_name"] != "UserPromptSubmit" {
        return None;
    }
    let bot = v.get("bot").and_then(|b| b.as_str())?;
    if !spoken_bots().lock().contains(bot) {
        return None;
    }
    Some(serde_json::json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": SPOKEN_STYLE } }).to_string())
}

fn handle_hook(hive: &Hive, v: &Value) {
    let bot = v.get("bot").and_then(|b| b.as_str()).unwrap_or("").to_string();
    if bot.is_empty() {
        return;
    }
    let ev = &v["event"];
    let name = ev.get("hook_event_name").and_then(|s| s.as_str()).unwrap_or("").to_string();
    let tool = ev.get("tool_name").and_then(|s| s.as_str()).map(|s| s.to_string());
    let message = ev.get("message").and_then(|s| s.as_str()).map(|s| s.to_string());
    let ts = crate::state::now_ms();

    match name.as_str() {
        "SessionStart" => hive.set_status(&bot, "idle", None, None),
        "UserPromptSubmit" => hive.set_status(&bot, "working", None, None),
        "PreToolUse" => {
            let detail = tool_summary(tool.as_deref().unwrap_or(""), &ev["tool_input"]);
            hive.set_status(&bot, "working", detail, tool.clone());
        }
        "PostToolUse" => {
            // answered in the terminal instead: drop the matching chat card
            clear_prompts(hive, &bot, |p| Some(p.tool.as_str()) == tool.as_deref() && p.input == ev["tool_input"]);
            hive.set_status(&bot, "working", None, None)
        }
        "Notification" => {
            let msg = message.clone().unwrap_or_else(|| "needs your attention".into());
            // a permission request already shown (or just answered) in the chat: not a terminal prompt
            if msg.to_lowercase().contains("permission") && prompt_active(hive, &bot) {
                return;
            }
            // idle-prompt notifications ("waiting for your input") aren't blocking requests
            if msg.to_lowercase().contains("waiting for your input") {
                hive.set_status(&bot, "idle", None, None);
            } else {
                hive.set_status(&bot, "needs_you", Some(msg.clone()), None);
                hive.notify_bot(&bot, &format!("{bot} needs you"), &msg);
                hive.push_feed("status", Some(&bot), format!("{bot} needs you"), Some(msg), None);
            }
        }
        "Stop" => {
            clear_prompts(hive, &bot, |_| true);
            let was = hive.status.lock().get(&bot).map(|s| s.status.clone());
            hive.set_status(&bot, "idle", None, None);
            if was.as_deref() == Some("working") {
                hive.notify_bot(&bot, &format!("{bot} finished"), "Ready for your next message");
            }
        }
        "SessionEnd" => {
            clear_prompts(hive, &bot, |_| true);
            hive.set_status(&bot, "stopped", None, None)
        }
        _ => {}
    }
    hive.emit(
        "hook-event",
        HookEvent {
            bot,
            event: name,
            tool,
            input: ev.get("tool_input").map(truncate_json),
            response: ev.get("tool_response").map(|r| truncate_json(r)),
            message,
            ts,
        },
    );
}

static ANSWERED: std::sync::OnceLock<parking_lot::Mutex<std::collections::HashMap<String, std::time::Instant>>> = std::sync::OnceLock::new();
fn answered() -> &'static parking_lot::Mutex<std::collections::HashMap<String, std::time::Instant>> {
    ANSWERED.get_or_init(Default::default)
}
fn prompt_active(hive: &Hive, bot: &str) -> bool {
    hive.prompts.lock().iter().any(|(p, _)| p.bot == bot)
        || answered().lock().get(bot).map(|t| t.elapsed() < Duration::from_secs(8)).unwrap_or(false)
}

const PROMPT_WAIT: Duration = Duration::from_secs(59 * 60);

/// Holds a PermissionRequest hook open until the user answers in the chat.
fn handle_permission(hive: &Hive, v: &Value) -> String {
    let bot = v["bot"].as_str().unwrap_or("").to_string();
    let ev = &v["event"];
    let tool = ev["tool_name"].as_str().unwrap_or("").to_string();
    if bot.is_empty() || tool.is_empty() {
        return "{}".into();
    }
    let input = ev.get("tool_input").cloned().unwrap_or(Value::Null);
    let prompt = crate::state::Prompt {
        id: uuid::Uuid::new_v4().simple().to_string(),
        bot: bot.clone(),
        tool: tool.clone(),
        summary: tool_summary(&tool, &input),
        suggestions: ev.get("permission_suggestions").filter(|s| s.as_array().is_some_and(|a| !a.is_empty())).cloned(),
        input,
        ts: crate::state::now_ms(),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    hive.prompts.lock().push((prompt.clone(), tx));
    hive.emit("prompt", &prompt);
    let label = if tool == "AskUserQuestion" { "Has a question for you".to_string() } else { format!("Wants to use {tool}") };
    hive.set_status(&bot, "needs_you", Some(label.clone()), Some(tool.clone()));
    hive.notify_bot(&bot, &format!("{bot} needs you"), &label);

    let answer = rx.recv_timeout(PROMPT_WAIT).unwrap_or(Value::Null);
    hive.prompts.lock().retain(|(p, _)| p.id != prompt.id);
    answered().lock().insert(bot.clone(), std::time::Instant::now());
    hive.emit("prompt-done", serde_json::json!({ "id": prompt.id, "bot": bot }));
    match answer.get("behavior").and_then(|b| b.as_str()) {
        Some("allow") | Some("deny") => {
            hive.set_status(&bot, "working", None, None);
            serde_json::json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": answer } }).to_string()
        }
        _ => "{}".into(), // no decision: Claude Code asks in the terminal as usual
    }
}

/// The user's answer to a chat prompt. `decision` is `{behavior: allow, updatedInput?}`,
/// `{behavior: deny, message?}`, or `null` to fall back to the terminal.
pub fn resolve_prompt(hive: &Hive, id: &str, decision: Value) -> Result<(), String> {
    let list = hive.prompts.lock();
    let (_, tx) = list.iter().find(|(p, _)| p.id == id).ok_or("This request was already answered")?;
    tx.send(decision).map_err(|_| "This request is no longer waiting".to_string())
}

pub fn clear_prompts(hive: &Hive, bot: &str, matches: impl Fn(&crate::state::Prompt) -> bool) {
    for (_, tx) in hive.prompts.lock().iter().filter(|(p, _)| p.bot == bot && matches(p)) {
        let _ = tx.send(Value::Null);
    }
}

pub fn pending_prompts(hive: &Hive) -> Vec<crate::state::Prompt> {
    hive.prompts.lock().iter().map(|(p, _)| p.clone()).collect()
}

fn truncate_json(v: &Value) -> Value {
    let s = v.to_string();
    if s.len() > 20_000 {
        let mut end = 20_000;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        Value::String(format!("{}…", &s[..end]))
    } else {
        v.clone()
    }
}

/// A short human label for what a tool call is doing ("npm test", "src/main.rs").
pub fn tool_summary(tool: &str, input: &Value) -> Option<String> {
    let s = |k: &str| input.get(k).and_then(|v| v.as_str()).map(|s| s.to_string());
    let short = |p: String| p.rsplit(['/', '\\']).take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
    let r = match tool {
        "Bash" => s("description").or_else(|| s("command")),
        "Read" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => s("file_path").map(short),
        "Grep" | "Glob" => s("pattern"),
        "WebSearch" => s("query"),
        "WebFetch" => s("url"),
        "Task" | "Agent" => s("description"),
        _ => s("url").or_else(|| s("action")).or_else(|| s("description")),
    };
    r.map(|x| x.chars().take(90).collect())
}

/// `hive hook` — invoked by Claude Code hooks. Reads stdin, forwards, always exits 0. Prints only the
/// user's decision for PermissionRequest, and the voice-mode note for UserPromptSubmit (nothing otherwise, so
/// Claude Code falls back to the terminal).
pub fn run_client() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let (Ok(port), Ok(token), Ok(bot)) = (crate::state::env_var("PORT"), crate::state::env_var("TOKEN"), crate::state::env_var("BOT")) else {
        return;
    };
    let event: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    let permission = event["hook_event_name"] == "PermissionRequest";
    let prompt = event["hook_event_name"] == "UserPromptSubmit";
    let body = serde_json::json!({ "bot": bot, "event": event }).to_string();
    let wait = if permission { PROMPT_WAIT + Duration::from_secs(30) } else { Duration::from_millis(800) };
    if let Some(out) = post(&port, &token, "/hook", &body, wait) {
        if (permission || prompt) && out.contains("hookSpecificOutput") {
            print!("{out}");
        }
    }
}

pub fn post(port: &str, token: &str, path: &str, body: &str, timeout: Duration) -> Option<String> {
    let addr = format!("127.0.0.1:{port}").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n{TOKEN_HEADER}: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut raw = vec![];
    let _ = stream.read_to_end(&mut raw);
    parse_response(&raw)
}

/// Splits headers from body and undoes chunked framing at the byte level, then decodes UTF-8 once.
/// (Decoding before de-chunking fails when a chunk boundary cuts through a multi-byte character.)
fn parse_response(raw: &[u8]) -> Option<String> {
    let sep = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&raw[..sep]).to_ascii_lowercase();
    let body = &raw[sep + 4..];
    let bytes = if head.lines().any(|l| l.starts_with("transfer-encoding:") && l.contains("chunked")) { dechunk(body) } else { body.to_vec() };
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn dechunk(mut rest: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    while let Some(eol) = rest.windows(2).position(|w| w == b"\r\n") {
        let size = std::str::from_utf8(&rest[..eol]).ok().and_then(|s| usize::from_str_radix(s.split(';').next().unwrap_or("").trim(), 16).ok()).unwrap_or(0);
        let data = &rest[eol + 2..];
        if size == 0 || data.len() < size {
            break;
        }
        out.extend_from_slice(&data[..size]);
        rest = data[size..].strip_prefix(b"\r\n").unwrap_or(&data[size..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_boundary_inside_multibyte_char() {
        let text = "é".repeat(5) + " — done";
        let b = text.as_bytes();
        // cut the first chunk in the middle of a 2-byte "é"
        let (a, c) = b.split_at(3);
        let mut raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for part in [a, c] {
            raw.extend(format!("{:x}\r\n", part.len()).as_bytes());
            raw.extend(part);
            raw.extend(b"\r\n");
        }
        raw.extend(b"0\r\n\r\n");
        assert_eq!(parse_response(&raw).as_deref(), Some(text.as_str()));
    }

    #[test]
    fn body_mentioning_chunked_is_not_dechunked() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 30\r\n\r\nuse transfer-encoding: chunked";
        assert_eq!(parse_response(raw).as_deref(), Some("use transfer-encoding: chunked"));
    }

    #[test]
    fn large_non_ascii_reply_round_trips_through_the_server_framing() {
        // what tiny_http used to do for ≥32 KB replies: 8 KB chunks cut at byte offsets
        let text = "Résumé — naïve café ".repeat(2500);
        let mut raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for part in text.as_bytes().chunks(8192) {
            raw.extend(format!("{:x}\r\n", part.len()).as_bytes());
            raw.extend(part);
            raw.extend(b"\r\n");
        }
        raw.extend(b"0\r\n\r\n");
        assert_eq!(parse_response(&raw).as_deref(), Some(text.as_str()));
    }
}

#[cfg(test)]
mod token_header_tests {
    use super::*;

    /// What `post` sends must be what the server reads (they once disagreed: every call got 403).
    #[test]
    fn post_sends_the_header_the_server_reads() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port().to_string();
        let t = std::thread::spawn(move || {
            let req = server.recv().unwrap();
            let got = request_token(req.headers());
            let _ = req.respond(tiny_http::Response::from_string("ok"));
            got
        });
        assert_eq!(post(&port, "abc123", "/mcp", "{}", Duration::from_secs(5)).as_deref(), Some("ok"));
        assert_eq!(t.join().unwrap().as_deref(), Some("abc123"));
    }

    #[test]
    fn legacy_header_still_accepted() {
        let h: tiny_http::Header = "X-Hive-Token: old".parse().unwrap();
        assert_eq!(request_token(&[h]).as_deref(), Some("old"));
    }

    #[test]
    fn voice_mode_note_only_for_spoken_bots() {
        set_spoken_bots(vec!["Review".into()]);
        let ev = |bot: &str, name: &str| serde_json::json!({ "bot": bot, "event": { "hook_event_name": name } });
        let out = spoken_context(&ev("Review", "UserPromptSubmit")).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit");
        assert!(v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().contains("HEAR"));
        assert!(spoken_context(&ev("Coder", "UserPromptSubmit")).is_none());
        assert!(spoken_context(&ev("Review", "Stop")).is_none());
        set_spoken_bots(vec![]);
        assert!(spoken_context(&ev("Review", "UserPromptSubmit")).is_none());
    }
}
