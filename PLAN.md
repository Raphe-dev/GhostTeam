# GhostTeam — a local, open-source "bot team" for Claude Code

> **GhostTeam** (renamed from the working title "Hive"). A desktop app that turns your existing Claude Code install into a team of persistent, named bots with their own memory, an orchestrator that coordinates them, live code diffs, Chrome access, scheduled tasks and a dashboard of your Claude Code history. Inspired by Grok Bot, but local-first, Obsidian-native and open source.

---

## 1. Goals and non-goals

### Goals
1. **Plug and play for any Claude Code user.** Install the app, pick or create a vault, and it works. It uses the `claude` CLI and login you already have, with no API keys and no extra accounts.
2. **Persistent bots.** Each bot has a name, role, avatar, model, tools and its **own memory**, and keeps that memory between sessions.
3. **An orchestrator bot** that plans the work, spawns bots, briefs them, collects their results and reports back. Like Grok Bot's "Team Lead".
4. **Agentic chat with code.** A rich chat view of each bot's work (messages, tool calls, file edits), plus a real terminal, plus a live **diff panel** for its worktree.
5. **An Obsidian-compatible vault** holds all bot memory, journals, reports, schedules and arbitrary files (PDF, code, images, etc.).
6. **Scheduled tasks** per bot, local or cloud, with notifications when results land.
7. **Chrome:** any bot can open and work in Chrome tabs when needed.
8. **A Claude Code Manager:** a dashboard of all local Claude Code session history (projects, sessions, tokens, tools, files) with search and resume.
9. **Clean open source:** easy to build, easy to contribute to, signed releases for macOS, Windows and Linux.

### Non-goals (v1)
- Not a replacement for Claude Code. GhostTeam **hosts** real interactive `claude` sessions; it doesn't reimplement the agent.
- No `claude -p` or Agent SDK automation (see §3).
- No cloud backend, accounts or telemetry run by GhostTeam.
- No multi-user or team sync (the vault can be synced with git, iCloud or Obsidian Sync by the user).
- No support for other agent CLIs (Codex etc.) in v1. The design keeps a `Runner` trait so it could be added later.

---

## 2. Product overview

### Main screens
| Screen | What it shows |
|---|---|
| **Mission Control** (home) | Bot cards with live status (idle, working, needs you, scheduled), an activity feed, a notifications inbox, today's reports and quick stats. |
| **Bot workspace** | Left: bot list. Centre: chat view plus composer. Right panel tabs: **Diff · Terminal · Memory · Files · Schedules · Browser**. |
| **Team room** | Group-chat-style view of a project: orchestrator plans, handoffs between bots, approvals, results. |
| **Vault** | File tree, Markdown preview and edit, PDF viewer, code viewer, "Open in Obsidian". |
| **Schedules** | Calendar and list of all bots' scheduled tasks, with last run, next run and results. |
| **Claude Code Manager** | Dashboard of local Claude Code usage and session history. |
| **Settings / Onboarding** | Environment checks, vault location, starter bots, integrations. |

### Visual direction: inspired by BoardUI
BoardUI (boardui.com) is a Tailwind-based React design system for dashboards and agentic AI interfaces. Its free tier is MIT-licensed. We take **visual inspiration** and rebuild the components in Vue. Where we adapt anything from the MIT tier (tokens, for example), we credit it in `NOTICE`. **Nothing is copied from the Pro tier.**

Patterns to adopt:
- **Left sidebar navigation** with ⌘K quick search, count badges (unread reports, bots needing you), and Settings and Support at the bottom.
- **Modular cards:** stat tiles with big numbers and deltas, charts with Day/Week/Month toggles, alert and notification cards with timestamps.
- **Agentic chat:** a glass-style composer with attachments, model and effort selectors, and an **iridescent glow around the composer while a bot is working**. Includes thinking and progress indicators, a sources panel for web research and **multi-agent group chat**.
- **Avatars:** circular, with an initial or emoji, and a per-bot accent colour used everywhere that bot appears.
- **Light and dark themes** via CSS variables, with dark as the default. Dedicated chart tokens and gradient area charts.
- **Hover focus on charts:** the hovered segment highlights, the rest dim, and the stat tiles update to match.

Design tokens live in `ui/src/styles/tokens.css` as Tailwind v4 `@theme` variables, so the whole look can be re-themed.

---

## 3. Guardrails (design constraints, not afterthoughts)

These keep GhostTeam aligned with how Claude subscriptions are meant to be used and make it safe to publish.

1. **Interactive sessions only.** GhostTeam starts `claude` in a real terminal (PTY), exactly as if you ran it yourself. It never uses `claude -p`, `--print`, stream-json mode or the Agent SDK. Billing rules for programmatic use have changed several times in 2026, and we don't want users surprised.
2. **A human starts the work.** GhostTeam never types prompts into a session on its own, whether on a timer, a loop or a schedule. Text reaches a bot's session only when:
   - the user sends it from the composer, or
   - the user approves an orchestrator request in an approval card (see §6.4).
3. **Scheduling uses Claude Code's own features** (Desktop scheduled tasks, cloud scheduled tasks via `/schedule`, `/loop`). GhostTeam **displays, organises and reacts to** them; it doesn't run its own cron that drives Claude.
4. **Never touch credentials.** GhostTeam never reads, copies or stores Claude OAuth tokens or `~/.claude` credential files.
5. **Don't mutate the user's global config.** Hooks and settings are injected per session with `--settings <file>`, never by editing `~/.claude/settings.json`. Uninstalling GhostTeam leaves Claude Code exactly as it was.
6. **Read-only on history.** The Claude Code Manager only reads `~/.claude/projects/**`. Archiving copies; it never moves or deletes.
7. **No telemetry by default.** Crash reports are opt-in only.
8. **Trademark-clean.** The product name doesn't include "Claude". The README says "for Claude Code" and includes a "not affiliated with Anthropic" notice.

---

## 4. Architecture

```
┌──────────────────────────────── Tauri 2 app ────────────────────────────────┐
│  Vue 3 UI (WebView)                                                          │
│  ├─ Mission Control · Bot workspace · Team room · Vault · Schedules · CC Mgr │
│  ├─ xterm.js (WebGL)  ├─ Monaco diff/editor  ├─ pdf.js  ├─ ECharts            │
│  └─ Pinia stores  ◄── Tauri events (pty output, hook events, fs changes) ──┐ │
│                   ──► Tauri commands (spawn, write, git, vault, index) ──┐ │ │
├──────────────────────────────────────────────────────────────────────────┼─┼─┤
│  Rust core                                                                │ │ │
│  ├─ session_mgr   portable-pty: one PTY per bot running `claude …`  ◄─────┘ │ │
│  ├─ transcript    tails ~/.claude/projects/<cwd>/<session-id>.jsonl ────────┘ │
│  ├─ hooks_rx      local socket / HTTP on 127.0.0.1 (token-protected)          │
│  ├─ hive_mcp      MCP server (rmcp) exposed to the orchestrator               │
│  ├─ git_svc       git2: worktrees, diff, stage, commit, discard              │
│  ├─ vault         notify watcher, frontmatter parse, file ops                 │
│  ├─ indexer       SQLite + tantivy over Claude Code transcripts + vault       │
│  ├─ schedules     reads Desktop/cloud schedule metadata, watches results     │
│  └─ notify        OS notifications, optional ntfy/Telegram webhook           │
└──────────────────────────────────────────────────────────────────────────────┘
        │ spawns                         ▲ hook events (JSON)
        ▼                                │
  `claude` CLI (user's install & login) ─┘  ── tools ──► Chrome (Claude in Chrome)
        │  MCP (stdio)                                    ► Playwright MCP (optional)
        └──► hive-mcp sidecar ──► Rust core
```

### 4.1 Tech stack

**Frontend**
- Vue 3 + TypeScript + Vite
- Tailwind CSS v4, Reka UI (headless Vue primitives, the base of shadcn-vue) and VueUse
- Pinia (state) and Vue Router
- `@xterm/xterm` with the WebGL, fit, search and web-links add-ons
- `monaco-editor` (diff editor and code viewer)
- `markdown-it` with Shiki (chat and Markdown rendering), `pdfjs-dist`
- ECharts via `vue-echarts` (dashboard charts)

**Backend (Rust)**
- `tauri` 2, `tokio`
- `portable-pty` (ConPTY on Windows, openpty on Unix)
- `notify` (fs watching), `git2` (or `gix` later)
- `rusqlite` with bundled SQLite (index), `tantivy` (full-text search)
- `serde` / `serde_json` (tolerant JSONL parsing), `gray_matter` or `serde_yaml` (frontmatter)
- `rmcp` (official Rust MCP SDK) for the hive MCP server
- `axum` or `interprocess` (hook receiver)
- Tauri plugins: `notification`, `updater`, `shell`, `dialog`, `store`, `single-instance`, `deep-link`

**Sidecars** (small Rust binaries shipped with the app)
- `hive-hook`: called by Claude Code hooks. It reads the hook JSON on stdin and forwards it to the app. Cross-platform, with no dependency on curl or bash.
- `hive-mcp`: a stdio MCP server that proxies orchestrator tool calls to the app.

### 4.2 Why this shape
- **Tauri + Rust:** small install (~15 MB), low memory with many bots running, and PTY, file and git work in native code.
- **Real PTY sessions:** satisfies the guardrails, gives 100% Claude Code feature parity (slash commands, permission prompts, `/loop`, `/schedule`, plugins), and stays compatible with future Claude Code releases.
- **Transcript tailing for the chat view:** a rich UI without scraping terminal output. The terminal stays the source of truth; the JSONL transcript is the structured mirror.

---

## 5. The vault (Obsidian-compatible)

The vault is a normal folder. Open it in Obsidian and everything is readable and linkable. GhostTeam's private state lives in a dot-folder, which Obsidian ignores.

```
MyHive/                          ← vault root (user picks location)
├─ .obsidian/                    ← created by Obsidian, never touched by GhostTeam
├─ .ghostteam/
│  ├─ config.toml                ← vault-level settings
│  ├─ index.sqlite               ← search/metadata index (rebuildable)
│  ├─ sessions/<bot>.json        ← PTY ↔ session-id map, resume info
│  └─ settings/<bot>.json        ← generated per-bot --settings (hooks, MCP)
├─ Bots/
│  ├─ Orchestrator/
│  │  ├─ Bot.md                  ← profile (frontmatter) + human description
│  │  ├─ CLAUDE.md               ← identity & operating rules; imports @MEMORY.md
│  │  ├─ MEMORY.md               ← curated long-term memory (bot-maintained)
│  │  ├─ Journal/2026-12-01.md   ← daily log (auto-summarised from transcripts)
│  │  ├─ Reports/                ← outputs of tasks & schedules
│  │  └─ Inbox/                  ← messages from other bots / orchestrator
│  ├─ Coder/ …
│  ├─ Reviewer/ …
│  ├─ Researcher/ …
│  └─ Ops/ …
├─ Projects/
│  └─ acme-api.md                ← repo path(s), conventions, links to bots
├─ Schedules/
│  └─ ops-daily-brief.md         ← schedule record (frontmatter) + last results
├─ Files/                        ← anything: PDFs, code, images, datasets
└─ Archive/
   └─ Sessions/2026/12/…md       ← exported Claude Code transcripts (optional)
```

### 5.1 `Bot.md` frontmatter
```yaml
---
type: bot
name: Coder
role: Implements features and fixes in assigned worktrees
avatar: "🛠️"
color: "#7C5CFF"
model: opus            # passed as --model
effort: high
permission_mode: default
chrome: false          # launch with --chrome
browser: none          # none | chrome | playwright
projects: ["[[acme-api]]"]
tools_deny: []
created: 2026-12-01
---
```

### 5.2 Memory model
- **CLAUDE.md** (per bot): who the bot is, how it works, where its memory is, and how to write reports. It ends with `@MEMORY.md`, so the memory file loads automatically through Claude Code's import syntax.
- **MEMORY.md:** curated and kept short (under 200 lines). The bot updates it at the end of meaningful work. Older detail moves to topic notes such as `Bots/Coder/Notes/auth.md`, linked with wikilinks.
- **Journal:** an optional nightly "Archivist" pass. The user starts it, or it runs as a Desktop scheduled task. It summarises the day's transcripts for each bot into `Journal/` and suggests MEMORY.md updates.
- **Shared knowledge:** `Projects/*.md` and anything in `Files/` can be imported or linked by any bot.

### 5.3 Giving a bot its identity at launch (verify in the M0 spike)
Preferred: the session's working folder is the code worktree, and identity is added with
`claude --append-system-prompt-file <vault>/Bots/Coder/CLAUDE.md --add-dir <vault>/Bots/Coder --add-dir <vault>/Files`.
Fallbacks, in order: `--agent <name>` with a generated agent definition, or a launch folder of `Bots/<name>/` plus `--add-dir <worktree>`.
The spike picks the option that (a) loads memory reliably, (b) keeps the project's own CLAUDE.md loading and (c) works on all three OSes.

---

## 6. Core features: detailed design

### 6.1 Bot sessions (Rust `session_mgr`)
- One PTY per running bot: `claude --session-id <uuid> --settings <generated.json> [--model …] [--chrome] [identity flags]`.
- `--session-id` means we know the transcript path up front, so the chat view can tail it immediately.
- To resume after an app restart: `claude --resume <uuid>`.
- PTY output is streamed to the UI as Tauri events and batched every ~16 ms. A ring buffer keeps scrollback, so terminals can re-attach.
- Status comes from hooks: `UserPromptSubmit` → working, `Notification` → needs you, `Stop` → idle, `SessionEnd` → stopped.
- Lifecycle: start, stop (graceful `/exit`, then kill after a timeout), restart, and duplicate (fork a session for an experiment).

### 6.2 Agentic chat view
- **Source:** the session's JSONL transcript, tailed incrementally. A tolerant parser handles user and assistant messages, thinking (collapsed), tool_use and tool_result, and subagent sidechains. **Unknown record types are kept and rendered generically**, since the format isn't a stable public API.
- **Rendering:** Markdown with Shiki code blocks. Each tool call is a card (Bash shows the command and collapsible output; Read and Grep show the path; WebSearch shows a sources panel; Chrome tools show the page and action).
- **Edit and Write calls render as inline mini-diffs**, with a jump to the full diff panel.
- **Composer:** text, attachments (files are copied into `Files/` and referenced by path), model and effort chips, slash-command autocomplete. On send, GhostTeam writes the text into the PTY using bracketed paste, then Enter. **Only on an explicit user action.**
- **Permission prompts:** a `Notification` hook raises a "needs you" banner. The user answers in the terminal tab or with quick buttons that send the matching keystroke (still a user action).
- The glow animation runs on the composer while the status is "working".

### 6.3 Code diffs and worktrees
- For each project, coding bots get a worktree: `<repo>/../.hive-worktrees/<bot>-<task>` on branch `hive/<bot>/<task>`. It's created on assignment and cleaned up on merge or discard.
- The diff panel uses git2 to diff the worktree against its base, refreshed on fs events with a 300 ms debounce. A file list on the left, and the Monaco side-by-side or inline diff on the right.
- Actions: stage or unstage a file or hunk, discard, commit (message prefilled from the bot's last summary), open in editor (VS Code or Cursor via URI), create PR (via `gh` if installed).
- A "Changes" badge on the bot card shows files changed, plus/minus line counts and whether it's ahead of the base branch.

### 6.4 Orchestrator
The orchestrator is a bot like any other, with two extras: a team-lead identity, and the `hive` MCP server enabled.

**`hive` MCP tools**
| Tool | Effect | Needs approval? |
|---|---|---|
| `list_bots` / `get_bot(name)` | Read profiles, status, current task | No |
| `read_report(bot, path)` / `read_memory(bot)` | Read vault files | No |
| `create_bot(profile, claude_md)` | Writes `Bots/<name>/…` in the vault | **Yes:** approval card shows the profile |
| `start_bot(name, brief, project?)` | Starts the bot's PTY with `claude "<brief>"` | **Yes:** card shows the brief, with Approve / Edit / Deny |
| `send_message(bot, text)` | Appends to `Bots/<bot>/Inbox/` and shows it in the Team room | Delivered into a running session **only on approval** |
| `post_update(text)` | Posts to the Team room and notifies the user | No |
| `create_schedule(bot, spec)` | Writes a `Schedules/*.md` draft for the user to activate (§6.5) | User activates |

- **Approval cards** appear in the Team room and as OS notifications. Users can set per-project "auto-approve read-only tools", but **never** auto-approve `start_bot` or `send_message` delivery. That's the guardrail in §3.2.
- **Delegating inside one session:** the orchestrator can also use Claude Code's native subagents. GhostTeam generates `.claude/agents/<bot>.md` stubs that point at the vault memory. Native **agent teams** (experimental, `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`) can be toggled on per project. GhostTeam shows teammates as sub-cards under the orchestrator.
- **Team room** shows the orchestrator plan as a checklist, bot updates, approval cards and links to reports and diffs.

### 6.5 Scheduled tasks and notifications
There are three kinds of schedule, all using official Claude Code features:

| Kind | Runs where | Created by | How GhostTeam gets results |
|---|---|---|---|
| **Local** (Desktop scheduled task) | User's machine. Claude Desktop must be open and the machine awake. | The user in Claude Desktop, with GhostTeam's "Create in Claude Desktop" helper (prefilled prompt copied, deep link if available) | The task prompt writes to `Bots/<bot>/Reports/<date>-<task>.md`. GhostTeam's vault watcher fires a notification. GhostTeam also detects the run's transcript in `~/.claude/projects`. |
| **Cloud** (`/schedule`, formerly routines) | Anthropic cloud, so it works with the laptop closed. The minimum interval is 1 hour. | The bot runs `/schedule` in its own session (the user confirms in the terminal) | The task commits its report to the **vault's git remote** (optional private repo). GhostTeam runs `git pull` on a timer, and new reports trigger notifications. |
| **Session loop** (`/loop`) | Inside a running bot session. It's lost when the session closes and expires after ~7 days. | The bot or the user, in-session | The report convention plus the `Stop` hook. GhostTeam shows an expiry countdown and a "renew" reminder. |

- **Schedule records** (`Schedules/<id>.md`): frontmatter with `bot`, `kind`, `cron`, `prompt`, `report_path`, `status`, `last_run` and `next_run`, plus a body of past run links. It's the single place to see everything, even though execution lives in Claude Code.
- GhostTeam also reads `~/.claude/scheduled-tasks/*/SKILL.md` (Desktop tasks) to show existing tasks and link them to bots, matched by a `hive-bot:` marker in the prompt.
- **Prompt template** for scheduled bot work: it includes the bot identity, says to read MEMORY.md first, says to write the report to `<path>` with a fixed frontmatter (`status`, `summary`, `links`), and says to update MEMORY.md if anything durable was learned.
- **Notifications:** OS notifications (Tauri plugin), the in-app inbox, and optional push to the phone via an ntfy topic or Telegram bot webhook (user-provided, off by default). The notification shows the report summary from its frontmatter, with links to the report, its diff and the session.

### 6.6 Chrome
- **Primary:** per-bot `chrome: true` launches with `--chrome`, using the user's own Chrome and sign-ins through the Claude in Chrome extension. Onboarding checks for the extension and links to install it.
- **Isolated option:** `browser: playwright` adds the Playwright MCP server to that bot's `--settings`, with a separate browser profile under `.ghostteam/browsers/<bot>/`. Good for bots that shouldn't touch personal sessions.
- **Browser panel:** a live list of the tabs and actions the bot took (from PreToolUse and PostToolUse hooks on `mcp__claude-in-chrome__*` / `mcp__playwright__*`), with screenshots when the tool returns them and a "focus tab" button.

### 6.7 Claude Code Manager (dashboard)
Indexes `~/.claude/projects/**/*.jsonl`, including subagent transcripts, into SQLite and tantivy. It's incremental: it re-reads only files whose size or mtime changed.

- **Overview cards:** sessions this period, active days, tokens (input, output, cache read and write), top models, top projects, top tools, and an **estimated API-equivalent cost**, clearly labelled as an estimate (pricing table in a versioned JSON file).
- **Charts:** activity heatmap (GitHub-style), tokens over time (stacked area by model), sessions by project (bar), tool usage (radial), and a session-length distribution.
- **Sessions table:** project, start and end, duration, first prompt, model, tokens, files touched and a bot tag if run by GhostTeam. Filters by project, date, model and bot.
- **Session viewer:** the same renderer as the chat view (read-only), with full-text search across all sessions.
- **Actions:** **Resume** (opens a terminal tab with `claude --resume <id>` in the right folder), **Export to vault** (Markdown in `Archive/Sessions`), **Archive raw** (copies the JSONL to `.ghostteam/archive/`).
- **Retention warning:** reads `cleanupPeriodDays` (default 30) and warns when sessions are close to auto-deletion, with a one-click "archive before deletion".

### 6.8 Vault browser
- A tree with Obsidian-style wikilink resolution and backlinks (computed in the index).
- Viewers: Markdown (preview and edit with a CodeMirror 6 or Monaco Markdown mode), PDF (pdf.js), code (Monaco), images, CSV (table).
- Drag-and-drop upload into `Files/`. "Attach to bot" copies or links the file path into the composer.
- "Open in Obsidian" via `obsidian://open?vault=<name>&file=<path>`.

---

## 7. Hooks integration
Per-bot generated `--settings` file (in `.ghostteam/settings/<bot>.json`):
```json
{
  "hooks": {
    "SessionStart":     [{ "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "PreToolUse":       [{ "matcher": "*", "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "PostToolUse":      [{ "matcher": "*", "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "Notification":     [{ "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "Stop":             [{ "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }],
    "SessionEnd":       [{ "hooks": [{ "type": "command", "command": "<app>/hive-hook --bot Coder" }] }]
  },
  "mcpServers": { "hive": { "command": "<app>/hive-mcp", "args": ["--bot", "Coder"] } }
}
```
- `hive-hook` exits 0 immediately (non-blocking). If the app isn't running, it silently no-ops.
- Hooks are **observational only** in v1. They never block or alter tool calls.
- The socket uses a per-launch random token passed through an environment variable, so other local processes can't inject events.

---

## 8. Plug-and-play onboarding
1. **Environment check:** `claude --version` (minimum version pinned), logged in (checked by a harmless `claude` startup in a hidden PTY that exits immediately; tokens are never read), `git`, optional `gh`, Chrome and the extension, Obsidian.
2. **Vault:** create a new vault (with templates) or choose an existing Obsidian vault. GhostTeam adds `Bots/`, `Schedules/`, `Files/`, `Archive/` and `.ghostteam/`.
3. **Starter team:** Orchestrator, Coder, Reviewer, Researcher (Chrome on) and Ops (schedules), each with a tuned CLAUDE.md template. Users can untick any.
4. **Projects:** add repo folders. GhostTeam writes `Projects/<name>.md`.
5. **Optional:** a vault git remote (for cloud schedule results), and an ntfy or Telegram push target.
6. **First run:** opens Mission Control with a guided "Ask the Orchestrator to plan something" prompt that the user sends.

---

## 9. Repository layout
```
hive/
├─ README.md  LICENSE (GPL-3.0-or-later)  NOTICE  CONTRIBUTING.md  CODE_OF_CONDUCT.md  SECURITY.md
├─ docs/                     ← mdBook or VitePress site: user guide, architecture, ADRs
├─ templates/vault/          ← starter vault, bot CLAUDE.md templates
├─ ui/                       ← Vue 3 app
│  ├─ src/{views,components,stores,composables,lib,styles}
│  └─ src/styles/tokens.css  ← design tokens
├─ src-tauri/                ← Tauri app crate
│  └─ src/{commands,events,state}.rs
├─ crates/
│  ├─ hive-core/             ← session_mgr, vault, git_svc, schedules (no Tauri deps)
│  ├─ hive-transcript/       ← tolerant JSONL parser + fixtures (shared by chat & dashboard)
│  ├─ hive-index/            ← SQLite + tantivy indexer
│  ├─ hive-hook/             ← hook sidecar binary
│  └─ hive-mcp/              ← MCP sidecar binary
├─ fixtures/transcripts/     ← anonymised sample JSONL across CC versions
└─ .github/
   ├─ workflows/{ci.yml,release.yml}   ← tauri-action matrix build, sign, notarise
   └─ ISSUE_TEMPLATE/
```

---

## 10. Milestones

| # | Milestone | Scope | Exit criteria |
|---|---|---|---|
| **M0** | Spikes (≈1 week) | PTY `claude` in Tauri on mac, Win and Linux; `--session-id` + transcript tailing; identity injection options (§5.3); `--settings` hooks; composer → PTY paste reliability; xterm WebGL performance on WebKitGTK | A written ADR for each spike, and a go/no-go on the approach |
| **M1** | Shell + bots | App frame and sidebar, theming tokens, vault init and templates, bot CRUD, one PTY per bot, status from hooks | Run 5 bots side by side and restart the app with sessions resumed |
| **M2** | Chat + diffs | Transcript renderer, composer, worktrees, diff panel and git actions | A full code task in a bot, reviewed and committed from GhostTeam |
| **M3** | Claude Code Manager | Indexer, dashboard, session viewer, search, resume, export and archive | Indexes 1k+ sessions in under 10 s; incremental updates under 200 ms |
| **M4** | Orchestrator | hive-mcp, approval cards, Team room, inbox, native subagent stubs | The orchestrator plans, spawns 2 bots (approved) and summarises their reports |
| **M5** | Schedules + notifications | Schedule records, Desktop-task discovery, cloud-results git pull, `/loop` tracking, OS, ntfy and Telegram notifications | A daily Ops brief lands as a report and notifies on desktop and phone |
| **M6** | Chrome | `--chrome` toggle, Playwright option, browser activity panel | The Researcher bot completes a web task with its actions visible in GhostTeam |
| **M7** | Release v0.1 | Onboarding wizard, docs, signed installers, auto-update, Homebrew cask, winget, AUR | A fresh machine goes from download to a working team in under 5 minutes |

---

## 11. Testing strategy
- **Transcript parser:** golden tests against `fixtures/transcripts` from several Claude Code versions. A CI job alerts when a new CC release adds unknown record types (via a nightly job against the latest CLI with a canned session, if feasible).
- **Rust core:** unit tests for the vault, git and schedule parsing; integration tests that spawn a fake `claude` (a scripted PTY binary) so CI never calls the real model.
- **UI:** Vitest for stores and components, Playwright component tests for the chat renderer and diff panel.
- **End-to-end:** a manual release checklist on all three OSes with the real CLI.
- **Performance budgets:** idle app under 150 MB RSS with 5 bots running; PTY output latency under 30 ms; dashboard first paint under 1 s on a 1k-session history.

---

## 12. Risks and mitigations
| Risk | Impact | Mitigation |
|---|---|---|
| Transcript JSONL format changes (not a stable API) | Chat view or dashboard breaks | Tolerant parser, generic fallback rendering, fixtures per version, the terminal tab always works |
| Claude Code CLI flags change | Bot launch breaks | Minimum-version check, a flag capability probe (`claude --help` parse), ADRs for each flag used |
| Policy or billing changes for third-party tools | Users affected, project credibility | The guardrails in §3, a "How GhostTeam uses Claude Code" doc, tracking the official docs |
| Desktop scheduled tasks can't be fully created by file (schedule and folder aren't in SKILL.md) | Friction for local schedules | "Create in Claude Desktop" helper, a clear record in `Schedules/`, `/loop` and cloud alternatives |
| WebKitGTK performance on Linux | Laggy terminals | Canvas fallback renderer, throttled output batching, documented GPU flags |
| Composer → TUI paste quirks (multi-line, special keys) | Garbled prompts | Bracketed paste, a per-OS spike in M0, a fallback "type in terminal" hint |
| Agent teams are experimental | The feature may change | Optional per project; GhostTeam's own orchestrator doesn't depend on it |
| Transcripts deleted after 30 days | History lost from the dashboard | Retention warnings, one-click archive, optional auto-archive into `.ghostteam/archive` (copy only) |

---

## 13. Open questions
1. **Naming:** Decided: **GhostTeam** (was "Hive", which collides with Apache Hive). Bundle id `app.ghostteam.desktop`.
2. **License:** ~~Apache-2.0 or MIT?~~ **Decided: GPL-3.0-or-later** (copyleft: forks and resold copies must ship their source; keeps a patent grant). See `LICENSE` and `NOTICE`.
3. **Vault per project or one global vault?** Proposal: one global vault, with `Projects/` notes; multiple vaults supported later.
4. **Should cloud schedule results use the vault git remote, or a dedicated "hive-reports" repo?** Proposal: dedicated repo, to keep the private vault private.
5. **Mobile companion:** read-only PWA over Tailscale for reports and approvals? (Post-v1.)
6. **Codex and other CLIs behind a `Runner` trait:** post-v1.
7. **Which first-run starter bots?** Confirm the list and write their CLAUDE.md templates.

---

## 14. References
- Claude Code docs: CLI reference, hooks, subagents and agent memory, agent teams, memory and CLAUDE.md imports, `/loop` scheduled tasks, Desktop scheduled tasks, cloud scheduled tasks (`/schedule`), `.claude` directory and `cleanupPeriodDays`: https://code.claude.com/docs
- Claude Agent SDK and subscription usage (why GhostTeam avoids `-p` and the SDK): https://support.claude.com/en/articles/15036540
- BoardUI (visual inspiration): https://www.boardui.com
- Prior art to learn from: Claude Squad, FleetCode, Code Bar, ClickHouse multiagent-terminal, Opcode, Vibe Kanban, ccusage
- Obsidian URI scheme: https://help.obsidian.md/Extending+Obsidian/Obsidian+URI
