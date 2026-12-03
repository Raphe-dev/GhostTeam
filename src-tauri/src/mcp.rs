//! `hive mcp --bot <name>` — a tiny stdio MCP server exposed to the Orchestrator.
//! It proxies every tool call to the running GhostTeam app over the token-protected local socket.

use std::io::{BufRead, Write};
use std::time::Duration;

use serde_json::{json, Value};

fn tools() -> Value {
    let s = |d: &str| json!({ "type": "string", "description": d });
    json!([
        { "name": "list_bots", "description": "List every bot in the GhostTeam team with role, status and current activity.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "get_bot", "description": "Get one bot's profile, status, working folder and latest reports.", "inputSchema": { "type": "object", "properties": { "name": s("Bot name") }, "required": ["name"] } },
        { "name": "read_memory", "description": "Read a bot's MEMORY.md.", "inputSchema": { "type": "object", "properties": { "bot": s("Bot name") }, "required": ["bot"] } },
        { "name": "read_report", "description": "Read a report from a bot's Reports/ or Inbox/ folder. Omit path to list the bot's reports.", "inputSchema": { "type": "object", "properties": { "bot": s("Bot name"), "path": s("File name inside Reports/, or 'Inbox/<file>'") }, "required": ["bot"] } },
        { "name": "start_bot", "description": "PROPOSE starting a bot on a task. The user approves, edits or denies it in GhostTeam; nothing runs until then. If the bot is already running, the brief is delivered as its next message after approval. Write a brief that stands alone: goal, context, constraints, and where to write the report.", "inputSchema": { "type": "object", "properties": { "name": s("Bot name"), "brief": s("The full task brief") }, "required": ["name", "brief"] } },
        { "name": "send_message", "description": "Leave a message in a bot's Inbox. Delivery into a running session happens only if the user approves.", "inputSchema": { "type": "object", "properties": { "bot": s("Bot name"), "text": s("Message") }, "required": ["bot", "text"] } },
        { "name": "create_bot", "description": "PROPOSE creating a new specialist bot, optionally in a team (to set up a team, propose one bot per member with the same team). The user approves in GhostTeam.", "inputSchema": { "type": "object", "properties": {
            "name": s("Short name, letters/numbers/spaces"), "role": s("One-line role"), "avatar": s("One emoji"), "color": s("Hex colour like #7C5CFF"),
            "model": s("opus | sonnet | haiku"), "claude_md": s("The bot's identity and operating rules, in Markdown"),
            "team": s("Optional team name to put the bot in; the team is created if it doesn't exist yet") }, "required": ["name", "role", "claude_md"] } },
        { "name": "post_update", "description": "Post a short progress update to the Team room and notify the user.", "inputSchema": { "type": "object", "properties": { "text": s("Markdown update"), "title": s("Optional short title") }, "required": ["text"] } },
        { "name": "create_schedule", "description": "Draft a schedule record (Schedules/<id>.md) for recurring work. The user activates it in Claude Code.", "inputSchema": { "type": "object", "properties": {
            "bot": s("Bot name"), "title": s("Short title"), "cron": s("Cron expression or plain-English cadence"), "kind": s("local | cloud | loop"), "prompt": s("What the bot should do each run") }, "required": ["bot", "title", "cron", "prompt"] } },
        { "name": "list_requests", "description": "List your recent proposals (start_bot, send_message, create_bot) and whether the user approved or denied them.", "inputSchema": { "type": "object", "properties": {} } }
    ])
}

pub fn run(bot: String) {
    let port = crate::state::env_var("PORT").unwrap_or_default();
    let token = crate::state::env_var("TOKEN").unwrap_or_default();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "ghostteam", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "GhostTeam team tools. start_bot, send_message delivery and create_bot need the user's approval in the GhostTeam app."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let body = json!({ "bot": bot, "tool": msg["params"]["name"], "args": msg["params"]["arguments"] }).to_string();
                match crate::hooks::post(&port, &token, "/mcp", &body, Duration::from_secs(30)) {
                    Some(resp) => {
                        let v: Value = serde_json::from_str(&resp).unwrap_or(json!({ "text": resp, "is_error": true }));
                        Ok(json!({
                            "content": [{ "type": "text", "text": v["text"].as_str().unwrap_or("") }],
                            "isError": v["is_error"].as_bool().unwrap_or(false)
                        }))
                    }
                    None => Ok(json!({ "content": [{ "type": "text", "text": "The GhostTeam app isn't reachable. Ask the user to open GhostTeam." }], "isError": true })),
                }
            }
            _ => Err((-32601, format!("Method not found: {method}"))),
        };
        let Some(id) = id else { continue }; // notification
        let out = match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((code, m)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": m } }),
        };
        let _ = writeln!(stdout, "{out}");
        let _ = stdout.flush();
    }
}
