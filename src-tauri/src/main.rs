// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The same binary doubles as the hook forwarder and the orchestrator's MCP server,
    // so no extra sidecars (or curl/bash) are needed on any OS.
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("hook") => ghostteam_lib::hooks::run_client(),
        Some("statusline") => ghostteam_lib::usage::run_statusline(),
        Some("mcp") => {
            let bot = args.iter().position(|a| a == "--bot").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "Orchestrator".into());
            ghostteam_lib::mcp::run(bot)
        }
        _ => ghostteam_lib::run(),
    }
}
