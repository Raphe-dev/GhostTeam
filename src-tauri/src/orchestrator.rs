//! Server side of the `hive` MCP tools, plus approval cards.
//! Guardrail (PLAN §3.2): starting bots and delivering messages always need an explicit user approval.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::state::{now_ms, Approval, Hive};
use crate::{session, vault};

fn ok(text: impl Into<String>) -> Value {
    json!({ "text": text.into(), "is_error": false })
}
fn err(text: impl Into<String>) -> Value {
    json!({ "text": text.into(), "is_error": true })
}

fn find_bot(vault: &std::path::Path, name: &str) -> Option<vault::Bot> {
    let n = name.trim().to_lowercase();
    vault::list_bots(vault).into_iter().find(|b| b.id.to_lowercase() == n || b.profile.name.to_lowercase() == n)
}

pub fn handle_tool(hive: &Arc<Hive>, v: &Value) -> Value {
    // `bot` is set by the hook server from the caller's token, never taken from the request body
    let from = v["bot"].as_str().unwrap_or("").to_string();
    let tool = v["tool"].as_str().unwrap_or("");
    let a = &v["args"];
    let arg = |k: &str| a.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let Ok(vault) = hive.vault() else { return err("No vault is open in GhostTeam.") };
    // Every bot's session can see its own token, so a non-Orchestrator bot could call this endpoint
    // directly: these team tools are for bots marked `orchestrator: true` only.
    if !vault::read_bot(&vault, &from).map(|b| b.profile.orchestrator).unwrap_or(false) {
        return err("Only the Orchestrator can use GhostTeam's team tools.");
    }

    match tool {
        "list_bots" => {
            let status = hive.status.lock().clone();
            let teams: std::collections::HashMap<String, String> = vault::list_teams(&vault).into_iter().map(|t| (t.id, t.name)).collect();
            let lines: Vec<String> = vault::list_bots(&vault)
                .iter()
                .map(|b| {
                    let st = status.get(&b.id);
                    format!(
                        "- {} {} — {}{} · status: {}{} · folder: {}",
                        b.profile.avatar,
                        b.profile.name,
                        b.profile.role,
                        b.profile.extra.get("team").and_then(|t| t.as_str()).and_then(|t| teams.get(t)).map(|t| format!(" · team: {t}")).unwrap_or_default(),
                        st.map(|s| s.status.as_str()).unwrap_or("stopped"),
                        st.and_then(|s| s.detail.clone()).map(|d| format!(" ({d})")).unwrap_or_default(),
                        b.resolved_cwd
                    )
                })
                .collect();
            ok(lines.join("\n"))
        }
        "get_bot" => match find_bot(&vault, &arg("name")) {
            Some(b) => {
                let reports = vault::list_reports(&vault, Some(&b.id));
                let st = hive.status.lock().get(&b.id).cloned();
                ok(format!(
                    "{}\n\nStatus: {}\nWorking folder: {}\nModel: {}\n\nLatest reports:\n{}",
                    serde_yaml::to_string(&b.profile).unwrap_or_default(),
                    st.map(|s| s.status).unwrap_or_else(|| "stopped".into()),
                    b.resolved_cwd,
                    b.profile.model.clone().unwrap_or_default(),
                    reports
                        .iter()
                        .take(8)
                        .map(|r| format!("- {}/{} — {}", r.folder, r.name, r.meta.get("summary").and_then(|s| s.as_str()).unwrap_or("")))
                        .collect::<Vec<_>>()
                        .join("\n")
                ))
            }
            None => err(format!("No bot named {}", arg("name"))),
        },
        "read_memory" => match find_bot(&vault, &arg("bot")) {
            Some(b) => ok(std::fs::read_to_string(std::path::Path::new(&b.dir).join("MEMORY.md")).unwrap_or_else(|_| "(empty)".into())),
            None => err(format!("No bot named {}", arg("bot"))),
        },
        "read_report" => match find_bot(&vault, &arg("bot")) {
            Some(b) => {
                let p = arg("path");
                if p.is_empty() {
                    let list = vault::list_reports(&vault, Some(&b.id));
                    if list.is_empty() {
                        return ok("No reports yet.");
                    }
                    return ok(list.iter().map(|r| format!("- {}/{} ({})", r.folder, r.name, r.meta.get("status").and_then(|s| s.as_str()).unwrap_or("?"))).collect::<Vec<_>>().join("\n"));
                }
                let rel = if p.starts_with("Inbox/") || p.starts_with("Reports/") { p } else { format!("Reports/{p}") };
                match vault::safe_join(std::path::Path::new(&b.dir), &rel).and_then(|f| std::fs::read_to_string(f).map_err(|e| e.to_string())) {
                    Ok(s) => ok(s),
                    Err(e) => err(e),
                }
            }
            None => err(format!("No bot named {}", arg("bot"))),
        },
        "post_update" => {
            let title = Some(arg("title")).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Update from {from}"));
            hive.push_feed("update", Some(&from), title.clone(), Some(arg("text")), None);
            hive.notify(&title, &arg("text").chars().take(180).collect::<String>());
            ok("Posted to the Team room.")
        }
        "start_bot" => {
            let Some(b) = find_bot(&vault, &arg("name")) else { return err(format!("No bot named {}. Use list_bots.", arg("name"))) };
            let id = queue(hive, &from, "start_bot", &b.id, format!("Start {} {}", b.profile.avatar, b.profile.name), arg("brief"), Value::Null);
            ok(format!("Proposal #{id} queued. The user will approve, edit or deny it in GhostTeam. Check with list_requests."))
        }
        "send_message" => {
            let Some(b) = find_bot(&vault, &arg("bot")) else { return err(format!("No bot named {}", arg("bot"))) };
            let fname = format!("{}-from-{}.md", chrono::Local::now().format("%Y-%m-%d-%H%M%S"), from);
            let content = format!("---\nfrom: \"[[{from}]]\"\ndate: {}\n---\n{}\n", chrono::Local::now().to_rfc3339(), arg("text"));
            let _ = std::fs::write(std::path::Path::new(&b.dir).join("Inbox").join(&fname), content);
            let id = queue(hive, &from, "send_message", &b.id, format!("Message to {} {}", b.profile.avatar, b.profile.name), arg("text"), json!({ "file": fname }));
            ok(format!("Saved to {}'s Inbox as {fname}. Delivery into its session is proposal #{id}, pending user approval.", b.profile.name))
        }
        "create_bot" => {
            let name = arg("name");
            if !vault::valid_bot_name(&name) {
                return err("Bot names may contain letters, numbers, spaces, - and _ (max 40).");
            }
            if find_bot(&vault, &name).is_some() {
                return err(format!("A bot named {name} already exists."));
            }
            let team = Some(arg("team")).filter(|t| !t.trim().is_empty()).map(|t| format!(" in team {}", t.trim())).unwrap_or_default();
            // the look is picked now and kept on the proposal, so the face you approve is the bot you get
            let mut extra = a.clone();
            if let Some(o) = extra.as_object_mut() {
                o.insert("character".into(), random_look());
                let has_color = o.get("color").and_then(|c| c.as_str()).map(|c| c.starts_with('#') && c.len() >= 4).unwrap_or(false);
                if !has_color {
                    o.insert("color".into(), Value::String(BOT_COLORS[rand_below(BOT_COLORS.len())].into()));
                }
            }
            let id = queue(hive, &from, "create_bot", &name, format!("Create bot {} {}{team}", arg("avatar"), name), arg("claude_md"), extra);
            ok(format!("Proposal #{id} to create {name} queued for user approval."))
        }
        "create_schedule" => match crate::schedules::create_record(&vault, &arg("bot"), &arg("title"), &arg("cron"), &arg("kind"), &arg("prompt")) {
            Ok(p) => {
                hive.push_feed("update", Some(&from), format!("Drafted schedule: {}", arg("title")), Some(format!("For {} · {}", arg("bot"), arg("cron"))), Some(p.clone()));
                ok(format!("Draft written to {p}. The user activates it from the Schedules screen."))
            }
            Err(e) => err(e),
        },
        "list_requests" => {
            let list = hive.approvals.lock();
            let lines: Vec<String> = list.iter().rev().take(20).map(|a| format!("#{} {} → {} · {}", short(&a.id), a.kind, a.bot, a.status)).collect();
            ok(if lines.is_empty() { "No proposals yet.".into() } else { lines.join("\n") })
        }
        _ => err(format!("Unknown tool {tool}")),
    }
}

// Bot looks (same names as ui/src/lib/character.ts).
const BODIES: &[&str] = &["round", "boxy", "capsule", "cloud", "dome", "hex", "tv", "bean", "egg"]; // + "ghost"
const EYES: &[&str] = &["dots", "oval", "pixel", "visor", "line", "flat", "sleepy", "big", "heart", "star"];
const ACCESSORIES: &[&str] = &["antenna", "twin", "ears", "sprout", "headset", "glasses", "none"];
const BOT_COLORS: &[&str] = &["#C678DD", "#61AFEF", "#56B6C2", "#98C379", "#E5C07B", "#D19A66", "#E06C75", "#9DA5B4"];

fn rand_below(n: usize) -> usize {
    (uuid::Uuid::new_v4().as_u128() % n as u128) as usize
}

/// A look for a bot the Orchestrator proposes: it's a ghost crew, so half of them are ghosts.
fn random_look() -> Value {
    let body = if rand_below(2) == 0 { "ghost" } else { BODIES[rand_below(BODIES.len())] };
    json!({ "body": body, "eyes": EYES[rand_below(EYES.len())], "accessory": ACCESSORIES[rand_below(ACCESSORIES.len())] })
}

fn short(id: &str) -> &str {
    &id[..id.len().min(6)]
}

fn queue(hive: &Hive, from: &str, kind: &str, bot: &str, title: String, body: String, extra: Value) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    let a = Approval { id: id.clone(), ts: now_ms(), kind: kind.into(), from: from.into(), bot: bot.into(), title: title.clone(), body: body.clone(), extra, status: "pending".into() };
    hive.approvals.lock().push(a.clone());
    hive.save_approvals();
    hive.emit("approval", a);
    hive.push_feed("approval", Some(from), title.clone(), Some(body.chars().take(300).collect()), Some(id.clone()));
    hive.notify(&format!("Approval needed: {title}"), &body.chars().take(160).collect::<String>());
    short(&id).to_string()
}

/// Called from the UI when the user clicks Approve (optionally with an edited body) or Deny.
pub fn resolve(hive: &Arc<Hive>, id: &str, approve: bool, body: Option<String>) -> Result<(), String> {
    let mut a = {
        let list = hive.approvals.lock();
        list.iter().find(|a| a.id == id).cloned().ok_or("Approval not found")?
    };
    if a.status != "pending" {
        return Err(format!("Already {}", a.status));
    }
    if let Some(b) = body {
        a.body = b;
    }
    if approve {
        match a.kind.as_str() {
            "start_bot" | "send_message" => {
                let text = if a.kind == "send_message" { format!("Message from {} (also in your Inbox):\n\n{}", a.from, a.body) } else { a.body.clone() };
                let running = session::get(hive, &a.bot).is_ok();
                if running {
                    session::send_prompt(hive, &a.bot, &text)?;
                } else {
                    session::start_bot(hive, &a.bot, session::StartOpts { prompt: Some(text), ..Default::default() })?;
                }
            }
            "create_bot" => {
                let vault = hive.vault()?;
                let e = &a.extra;
                let g = |k: &str, d: &str| e.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(d).to_string();
                let mut extra = serde_json::Map::new();
                // proposals made before looks were picked have none: the bot keeps the name-based look their tile showed
                if let Some(c) = e.get("character").filter(|c| c.is_object()) {
                    extra.insert("character".into(), c.clone());
                }
                let team = g("team", "");
                if !team.trim().is_empty() {
                    let t = match vault::list_teams(&vault).into_iter().find(|t| t.name.eq_ignore_ascii_case(team.trim()) || t.id.eq_ignore_ascii_case(team.trim())) {
                        Some(t) => t,
                        None => match vault::create_team(&vault, team.trim()) {
                            Ok(t) => {
                                hive.emit("vault-changed", ());
                                t
                            }
                            // another approval for the same new team got there first
                            Err(e) => vault::list_teams(&vault).into_iter().find(|t| t.name.eq_ignore_ascii_case(team.trim())).ok_or(e)?,
                        },
                    };
                    extra.insert("team".into(), Value::String(t.id));
                }
                let profile = vault::BotProfile {
                    name: a.bot.clone(),
                    role: g("role", ""),
                    avatar: g("avatar", "🤖"),
                    color: g("color", "#7C5CFF"),
                    model: Some(g("model", "sonnet")),
                    effort: Some("medium".into()),
                    permission_mode: Some("default".into()),
                    extra,
                    ..Default::default()
                };
                let md = vault::render_bot_md(&profile, &format!("Created by {} on {}.", a.from, chrono::Local::now().format("%Y-%m-%d")));
                vault::write_bot(&vault, &a.bot, &md, &a.body, false)?;
                hive.emit("bots-changed", ());
            }
            _ => {}
        }
    }
    a.status = if approve { "approved".into() } else { "denied".into() };
    {
        let mut list = hive.approvals.lock();
        if let Some(x) = list.iter_mut().find(|x| x.id == id) {
            *x = a.clone();
        }
    }
    hive.save_approvals();
    hive.emit("approval", a.clone());
    hive.push_feed("approval", Some(&a.bot), format!("{} {}", if approve { "Approved" } else { "Denied" }, a.title), None, Some(a.id.clone()));
    Ok(())
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn about_half_of_proposed_bots_are_ghosts() {
        let n = 4000;
        let ghosts = (0..n).filter(|_| random_look()["body"] == "ghost").count();
        assert!((1800..2200).contains(&ghosts), "{ghosts} ghosts out of {n}");
        let l = random_look();
        assert!(EYES.contains(&l["eyes"].as_str().unwrap()) && ACCESSORIES.contains(&l["accessory"].as_str().unwrap()));
    }
}
