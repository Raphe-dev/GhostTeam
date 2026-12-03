//! Plan usage limits. When Claude Code answers "You've hit your 5-hour limit · resets 12:40pm", the bot shows
//! as stopped at a limit (not "working"), and, unless the user turned it off, carries on once the limit resets.
//!
//! Claude Code has its own auto-continue ("continuing automatically at 12:40pm · esc to cancel"). GhostTeam lets
//! it do its job, cancels it (with the Esc it asks for) when the user turned auto-continue off, and sends
//! "continue" itself when Claude Code's was cancelled or never armed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, NaiveTime, TimeZone};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Value;

use crate::state::{now_ms, Hive};

pub const CONTINUE_PROMPT: &str = "Continue where you left off.";
/// after the reset: a moment for the limit to really lift
const AFTER_RESET_MS: i64 = 20_000;
/// how long Claude Code's own auto-continue gets before GhostTeam steps in
const CC_GRACE_MS: i64 = 120_000;

#[derive(Clone, Serialize)]
pub struct LimitHit {
    pub bot: String,
    /// "5-hour limit · resets 12:40pm"
    pub text: String,
    /// when it resets (ms), if GhostTeam could tell
    pub reset_at: Option<i64>,
    /// Claude Code itself will continue at the reset
    pub cc_auto: bool,
    #[serde(skip)]
    gen: u64,
}

fn hits() -> &'static Mutex<HashMap<String, LimitHit>> {
    static H: OnceLock<Mutex<HashMap<String, LimitHit>>> = OnceLock::new();
    H.get_or_init(Default::default)
}
static GEN: AtomicU64 = AtomicU64::new(0);

pub fn current() -> Vec<LimitHit> {
    hits().lock().values().cloned().collect()
}

pub fn is_limited(bot: &str) -> bool {
    hits().lock().contains_key(bot)
}

pub fn text_of(bot: &str) -> Option<String> {
    hits().lock().get(bot).map(|h| h.text.clone())
}

/// The bot is moving again (you sent something, or it continued): forget the limit.
pub fn clear(hive: &Hive, bot: &str) {
    if hits().lock().remove(bot).is_some() {
        hive.emit("limit", serde_json::json!({ "bot": bot, "cleared": true }));
    }
}

/// `You've hit your 5-hour limit · resets 12:40pm (America/Toronto)` → "5-hour limit · resets 12:40pm (America/Toronto)"
fn limit_text(v: &Value) -> Option<String> {
    if v["type"] != "assistant" {
        return None;
    }
    let content = &v["message"]["content"];
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join(" "),
        _ => return None,
    };
    let rate = v["error"] == "rate_limit" || (v["isApiErrorMessage"] == true && text.contains("limit"));
    if !rate {
        return None;
    }
    let t = text.trim();
    Some(t.strip_prefix("You've hit your ").unwrap_or(t).to_string())
}

/// Some(true): Claude Code will continue by itself; Some(false): that was cancelled.
fn notice(v: &Value) -> Option<bool> {
    if v["type"] != "system" {
        return None;
    }
    let c = v["content"].as_str()?;
    if c.contains("continuing automatically at") || c.contains("set to continue automatically at") {
        Some(true)
    } else if c.contains("Automatic continue cancelled") {
        Some(false)
    } else {
        None
    }
}

fn record_ms(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v["timestamp"].as_str()?).ok().map(|d| d.timestamp_millis())
}

/// Called with each batch of new transcript lines of a running session.
pub fn on_lines(hive: &Arc<Hive>, bot: &str, session_started: i64, lines: &[String]) {
    for line in lines {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        // the transcript is read from the start: only what happened in this run counts
        if record_ms(&v).map(|t| t < session_started - 5_000).unwrap_or(true) {
            continue;
        }
        if let Some(text) = limit_text(&v) {
            hit(hive, bot, text);
        } else if let Some(auto) = notice(&v) {
            if let Some(h) = hits().lock().get_mut(bot) {
                h.cc_auto = auto;
            }
            if auto && !auto_on(hive) {
                cancel_cc_auto(hive, bot);
            }
            emit(hive, bot);
        } else if v["type"] == "assistant" && is_limited(bot) {
            // a real answer after the limit: it's running again
            clear(hive, bot);
            hive.set_status(bot, "working", None, None);
        }
    }
}

fn hit(hive: &Arc<Hive>, bot: &str, text: String) {
    let reset_at = reset_time(&text, Local::now()).or_else(|| usage_reset(hive, &text));
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    hits().lock().insert(bot.to_string(), LimitHit { bot: bot.to_string(), text: text.clone(), reset_at, cc_auto: false, gen });
    hive.set_status(bot, "limited", Some(text.clone()), None);
    hive.notify_bot(bot, &format!("{bot} hit a usage limit"), &text);
    hive.push_feed("status", Some(bot), format!("{bot} hit a usage limit"), Some(text), None);
    emit(hive, bot);
    schedule(hive.clone(), bot.to_string(), gen);
}

fn emit(hive: &Hive, bot: &str) {
    if let Some(h) = hits().lock().get(bot).cloned() {
        hive.emit("limit", h);
    }
}

pub fn auto_on(hive: &Hive) -> bool {
    hive.config.read().auto_continue.unwrap_or(true)
}

/// Turning auto-continue off also stops Claude Code's own (it says "esc to cancel").
pub fn set_auto(hive: &Hive, on: bool) -> Result<(), String> {
    hive.config.write().auto_continue = Some(on);
    hive.save_config()?;
    if !on {
        let armed: Vec<String> = hits().lock().values().filter(|h| h.cc_auto).map(|h| h.bot.clone()).collect();
        for b in armed {
            cancel_cc_auto(hive, &b);
        }
    }
    Ok(())
}

fn cancel_cc_auto(hive: &Hive, bot: &str) {
    if let Ok(s) = crate::session::get(hive, bot) {
        let _ = s.write(b"\x1b");
    }
    if let Some(h) = hits().lock().get_mut(bot) {
        h.cc_auto = false;
    }
}

/// Waits for the reset, then makes sure the bot carries on.
fn schedule(hive: Arc<Hive>, bot: String, gen: u64) {
    std::thread::spawn(move || loop {
        let Some(h) = hits().lock().get(&bot).cloned() else { return };
        if h.gen != gen {
            return; // a newer limit (or none) took over
        }
        // no known reset time: look again every 10 minutes
        let due = h.reset_at.map(|r| r + AFTER_RESET_MS + if h.cc_auto { CC_GRACE_MS } else { 0 }).unwrap_or(now_ms() + 600_000);
        let wait = due - now_ms();
        if wait > 0 {
            std::thread::sleep(Duration::from_millis(wait.min(60_000) as u64));
            continue;
        }
        if h.reset_at.is_none() || !auto_on(&hive) || crate::session::get(&hive, &bot).is_err() {
            if h.reset_at.is_none() {
                std::thread::sleep(Duration::from_secs(600));
                continue;
            }
            return; // off, or the session is gone: the user takes it from here
        }
        clear(&hive, &bot);
        if crate::session::send_prompt(&hive, &bot, CONTINUE_PROMPT).is_ok() {
            hive.set_status(&bot, "working", Some("Continuing after the usage limit reset".into()), None);
            hive.push_feed("status", Some(&bot), format!("{bot} continued after the usage limit reset"), None, None);
        }
        return;
    });
}

/// The reset time in Claude Code's message: "resets 12:40pm", "resets 3pm", "resets Mon 9am", "resets Dec 9, 3pm".
pub fn reset_time(text: &str, now: chrono::DateTime<Local>) -> Option<i64> {
    let after = text.split("resets ").nth(1)?;
    let when = after.split(" (").next()?.trim().trim_end_matches('.');
    let words: Vec<&str> = when.split(|c: char| c == ' ' || c == ',').filter(|w| !w.is_empty()).collect();
    let clock = words.last()?.to_lowercase();
    let (num, pm) = if let Some(n) = clock.strip_suffix("pm") { (n, true) } else if let Some(n) = clock.strip_suffix("am") { (n, false) } else { return None };
    let (h, m) = match num.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None => (num.parse::<u32>().ok()?, 0),
    };
    if h == 0 || h > 12 || m > 59 {
        return None;
    }
    let hour = (h % 12) + if pm { 12 } else { 0 };
    let time = NaiveTime::from_hms_opt(hour, m, 0)?;
    let today = now.date_naive();
    let date = match &words[..words.len() - 1] {
        [] => {
            if now.time() < time { today } else { today.succ_opt()? }
        }
        [day] => {
            let wd = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"].iter().position(|d| day.to_lowercase().starts_with(d))?;
            let ahead = (wd as i64 - today.weekday().num_days_from_monday() as i64).rem_euclid(7);
            let d = today + chrono::Days::new(ahead as u64);
            if ahead == 0 && now.time() >= time { d + chrono::Days::new(7) } else { d }
        }
        [mon, day, ..] => {
            let mi = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| mon.to_lowercase().starts_with(x))? as u32 + 1;
            let d: u32 = day.parse().ok()?;
            let this = NaiveDate::from_ymd_opt(today.year(), mi, d)?;
            if this < today { NaiveDate::from_ymd_opt(today.year() + 1, mi, d)? } else { this }
        }
    };
    Local.from_local_datetime(&date.and_time(time)).earliest().map(|d| d.timestamp_millis())
}

/// Fallback: the reset Claude Code reported on its status line (5-hour or weekly window).
fn usage_reset(hive: &Hive, text: &str) -> Option<i64> {
    let l = crate::usage::current(hive).limits?;
    let l = if text.to_lowercase().contains("week") { l.seven_day } else { l.five_hour };
    l.and_then(|x| x.resets_at).map(|s| if s < 10_000_000_000 { s * 1000 } else { s })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> chrono::DateTime<Local> {
        Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    #[test]
    fn reads_reset_times() {
        let now = at(2026, 12, 3, 11, 18); // a Thursday
        let ms = |y, mo, d, h, mi| at(y, mo, d, h, mi).timestamp_millis();
        assert_eq!(reset_time("5-hour limit · resets 12:40pm (America/Toronto)", now), Some(ms(2026, 12, 3, 12, 40)));
        assert_eq!(reset_time("5-hour limit · resets 1:50am (America/Toronto)", now), Some(ms(2026, 12, 4, 1, 50)), "already past today: tomorrow");
        assert_eq!(reset_time("5-hour limit · resets 3pm", now), Some(ms(2026, 12, 3, 15, 0)));
        assert_eq!(reset_time("weekly limit · resets Mon 9am (America/Toronto)", now), Some(ms(2026, 12, 7, 9, 0)));
        assert_eq!(reset_time("weekly limit · resets Dec 9, 3pm", now), Some(ms(2026, 12, 9, 15, 0)));
        assert_eq!(reset_time("weekly limit · resets Jan 2, 3pm", now), Some(ms(2027, 1, 2, 15, 0)));
        assert_eq!(reset_time("limit reached", now), None);
    }

    #[test]
    fn spots_limit_records() {
        let v: Value = serde_json::from_str(r#"{"type":"assistant","error":"rate_limit","isApiErrorMessage":true,"message":{"content":[{"type":"text","text":"You've hit your 5-hour limit · resets 12:40pm (America/Toronto)"}]}}"#).unwrap();
        assert_eq!(limit_text(&v).unwrap(), "5-hour limit · resets 12:40pm (America/Toronto)");
        let normal: Value = serde_json::from_str(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"You've hit your limit of patience, I'll explain"}]}}"#).unwrap();
        assert!(limit_text(&normal).is_none());
        let n: Value = serde_json::from_str(r#"{"type":"system","subtype":"informational","content":"Usage limit reached · continuing automatically at 12:40pm · esc to cancel"}"#).unwrap();
        assert_eq!(notice(&n), Some(true));
        let c: Value = serde_json::from_str(r#"{"type":"system","subtype":"informational","content":"Automatic continue cancelled · /rate-limit-options to wait again"}"#).unwrap();
        assert_eq!(notice(&c), Some(false));
    }
}
