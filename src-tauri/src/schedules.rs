//! Schedule records (Schedules/*.md) and discovery of Claude Desktop scheduled tasks.
//! GhostTeam never runs its own cron that drives Claude (PLAN §3.3): it displays and organises.

use serde::Serialize;
use std::path::Path;

use crate::vault::{frontmatter_json, split_frontmatter};

#[derive(Serialize)]
pub struct Schedule {
    pub id: String,
    pub source: String, // vault | desktop
    pub path: String,
    pub meta: serde_json::Value,
    pub body: String,
}

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(60).collect()
}

pub fn prompt_template(vault: &Path, bot: &str, title: &str, prompt: &str) -> String {
    let dir = vault.join("Bots").join(bot);
    format!(
        "hive-bot: {bot}\n\nYou are {bot}. Read {dir}/CLAUDE.md and {dir}/MEMORY.md first.\n\nTask — {title}:\n{prompt}\n\nWhen done, write a report to {dir}/Reports/<YYYY-MM-DD>-{slug}.md with frontmatter `status`, `summary` (one sentence) and `links`. Update MEMORY.md if you learned anything durable.",
        dir = dir.to_string_lossy(),
        slug = slug(title)
    )
}

pub fn create_record(vault: &Path, bot: &str, title: &str, cron: &str, kind: &str, prompt: &str) -> Result<String, String> {
    if title.trim().is_empty() {
        return Err("Title is required".into());
    }
    crate::vault::check_bot_id(bot)?;
    let id = slug(&format!("{bot}-{title}"));
    let kind = if kind.is_empty() { "local" } else { kind };
    let full = prompt_template(vault, bot, title, prompt);
    let meta = serde_json::json!({
        "type": "schedule", "bot": format!("[[{bot}]]"), "title": title, "kind": kind, "cron": cron,
        "status": "draft", "report_path": format!("Bots/{bot}/Reports/"), "created": chrono::Local::now().format("%Y-%m-%d").to_string(),
    });
    let body = format!("## Prompt\n\n```text\n{full}\n```\n\n## Runs\n\n");
    let rel = format!("Schedules/{id}.md");
    std::fs::create_dir_all(vault.join("Schedules")).map_err(|e| e.to_string())?;
    std::fs::write(vault.join(&rel), format!("---\n{}---\n{}", serde_yaml::to_string(&meta).unwrap(), body)).map_err(|e| e.to_string())?;
    Ok(rel)
}

pub fn list(vault: Option<&Path>) -> Vec<Schedule> {
    let mut out = vec![];
    if let Some(vault) = vault {
        if let Ok(rd) = std::fs::read_dir(vault.join("Schedules")) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                if p.extension().map(|x| x == "md").unwrap_or(false) {
                    if let Ok(s) = std::fs::read_to_string(&p) {
                        out.push(Schedule {
                            id: p.file_stem().unwrap().to_string_lossy().to_string(),
                            source: "vault".into(),
                            path: format!("Schedules/{}", e.file_name().to_string_lossy()),
                            meta: frontmatter_json(&s),
                            body: split_frontmatter(&s).1.to_string(),
                        });
                    }
                }
            }
        }
    }
    // Claude Desktop scheduled tasks (read-only)
    let dir = dirs::home_dir().unwrap_or_default().join(".claude").join("scheduled-tasks");
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path().join("SKILL.md");
            if let Ok(s) = std::fs::read_to_string(&p) {
                let body = split_frontmatter(&s).1.to_string();
                let mut meta = frontmatter_json(&s);
                if let Some(bot) = body.lines().find_map(|l| l.trim().strip_prefix("hive-bot:")) {
                    meta["bot"] = format!("[[{}]]", bot.trim()).into();
                }
                out.push(Schedule { id: e.file_name().to_string_lossy().to_string(), source: "desktop".into(), path: p.to_string_lossy().to_string(), meta, body });
            }
        }
    }
    out
}
