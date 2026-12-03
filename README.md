<p align="center">
  <img src="src-tauri/icons/icon.png" width="128" alt="GhostTeam logo: a friendly gradient ghost with two little ghost teammates peeking out behind it" />
</p>

<h1 align="center">GhostTeam</h1>

<p align="center">
  <b>A friendly crew of ghost bots that haunt your Claude Code, and get real work done.</b><br/>
  Local-first · open source · plain Markdown memory · you approve every move
</p>

<p align="center">
  <a href="https://raphe-dev.github.io/GhostTeam/"><b>🌐 Website</b></a> ·
  <a href="https://github.com/Raphe-dev/GhostTeam/releases/latest"><b>⬇️ Download</b></a> ·
  <a href="#getting-started"><b>🚀 Get started</b></a>
</p>

<p align="center">
  <img src="docs/screenshots/mission-control.png" alt="Mission Control: three teams of bots, who's working, who needs you, approvals and reports" />
</p>

> 👻 GhostTeam is an independent open-source project **for Claude Code**. It is not affiliated with or endorsed by Anthropic.

---

## So… what is it?

You already have Claude Code. GhostTeam turns it into a **whole team**.

Each bot is a little character with a name, a job, its own memory and its own working folder: a **Coder** in your repo, a **Reviewer** who reads every diff, a **Researcher** with a browser, a **Muse** who writes your bakery's newsletter. They stay around between sessions. They remember what they learned. A ghostly **Orchestrator** turns your goals into plans and suggests who should do what.

And you stay the boss. Bots can *propose* things all day long, but nothing starts and no message gets delivered until you click **Approve**.

Everything lives on your computer, in a folder of plain Markdown you can open in Obsidian. No cloud, no API keys, no telemetry.

## The tour

### 🏠 Mission Control: the whole crew at a glance

Who's working, who's stuck, who needs you, what got finished today. Ask the Orchestrator for anything from the big box at the top ("Add dark mode, then have Reviewer check it") and watch the plan come together.

Got a business, a side project *and* a life? Put bots into **teams**. Each team gets its own section, its own counters and its own shared memory.

### 💬 Bot workspaces: chat, diffs and the real terminal

<p align="center"><img src="docs/screenshots/bot-workspace.png" alt="A bot workspace: chat on the left, the code it changed on the right" /></p>

Every bot is a **real interactive Claude Code session**, so you get the full thing, not a watered-down copy. GhostTeam draws a nicer window around it:

- **Chat** with tool cards, inline diffs and live to-do lists, plus a "thinking" animation so you know it's alive.
- A side panel with **Files, Diff, Memory, Sessions, Reports, Schedules, Browser** and the raw **Console**, one tab away. The next section covers what they do.

### 🧰 What every bot can do

The side panel of a bot's workspace is its toolbox. Here's what's inside.

#### 🌐 Browse the web in your Chrome

Turn on **Chrome** in a bot's settings and it launches with `--chrome`. It then drives your real Chrome through the Claude in Chrome extension, with your own sign-ins.

The **Browser** tab keeps track of what it's doing:

- **Tabs:** every tab the bot opened, with its latest address. Click one to bring that tab to the front in Chrome (macOS).
- **Browser activity:** a live log of each page it opened, read, clicked or searched.

#### 🗂 Look through its files

The **Files** tab is a read-only browser for the bot's working folder:

- **This session** lists the files the bot read, created or edited, newest first.
- Markdown is rendered, images are shown, and code gets line numbers.
- If the bot edits the file you're looking at, the view refreshes by itself.
- One click shows the file's **Diff**, opens it in its default app, or reveals it in Finder.

#### 🔀 See exactly what changed

<p align="center"><img src="docs/screenshots/diff-panel.png" alt="The Diff panel: changed files as a folder tree on the left, the whole file with syntax colours and changed lines marked on the right" /></p>

Point a bot at a git repo and the **Diff** tab follows its changes live, laid out like an IDE:

- **Changed files on the left** as a folder tree, with lines added and removed for each file. Stack the list above the code instead if your panel is narrow.
- **Diff or Code.** *Diff* shows the classic red and green. *Code* shows the whole file with syntax colours: added lines get a green bar, and a red notch marks where lines were removed.
- **Who changed what?** Each file shows *who* touched it: a bot's face, ✳ for another Claude Code session, ✍️ for you (or a formatter, or a script).
- **Chat about this:** select a few lines (in *Diff* or *Code*) and a **💬 Chat about this** button appears. Type what should change and hit Enter. The bot gets the file, the line numbers and the exact code with your message, so there's no copy-pasting and no "which file?". **Add to message** drops the code into the chat box instead, so you can write more or quote several places.
- **Stage, discard and commit** without leaving the app. The commit message is suggested from the bot's last reply.
- **Open with IDE:** WebStorm, Cursor, VS Code, Zed, Xcode… whatever you have installed.

#### ⏰ Run jobs on a schedule

Daily briefs, weekly reports, dependency checks: give a bot recurring work from its **Schedules** tab or the **Schedules** page.

- **Jobs run on your machine:** with `/loop` inside the bot's live session, or as a Claude Desktop scheduled task (GhostTeam finds those by itself). Prefer jobs that run with your laptop closed? Claude Code's cloud `/schedule` works too.
- Each schedule is a plain Markdown record in `Schedules/` in your vault.
- When a job writes a report, GhostTeam notifies you.
- GhostTeam never types into a session on its own. You put the `/loop` or `/schedule` command in the composer and send it.

#### 🧠 Manage sessions and context

Every message re-reads the whole conversation, so long sessions get slower and use more of your plan. The **Sessions** tab, also one click away on the `ctx` pill in the header, keeps that in check:

- **A context meter** shows how many tokens the conversation uses. It compares them with the point where Claude Code will compact, read from Claude Code itself rather than guessed. It warns you past 50%.
- **Save & start fresh:** the bot updates its `MEMORY.md` and writes a handoff note, then a new session starts from both. You lose nothing that matters.
- **Compact** runs Claude Code's `/compact` in the same session. **Start fresh without saving** is there too.
- **Earlier sessions** are listed with their messages, tokens and lines of code. Read any of them in place, then **Switch to this session** to resume it right where it stopped. Sessions Claude Code has already deleted stay readable from GhostTeam's archive.

### 🧭 Team Room: one conversation, many ghosts

<p align="center"><img src="docs/screenshots/team-room.png" alt="Team Room filtered to one team, with an approval card from the Orchestrator" /></p>

Talk to the Orchestrator like a group chat. Pick a team with the pills at the top and the conversation stays scoped to that team's bots, so your bakery's plans don't leak into your day job. Approval cards show exactly what a bot will be asked to do. Edit it, approve it, or deny it.

### 🎙 Talk to your bots, out loud

Press the mic, say what you want, and it's sent. Turn on 🔊 and the bot answers out loud. While it works, it gives short spoken updates ("Reading through the files", "Running a command"), so you can step away from the screen and still follow along. English and French both work, and the bot replies in the language you spoke.

**All of it runs on your Mac.**
- **Your voice** is turned into text by [whisper.cpp](https://github.com/ggerganov/whisper.cpp) in the app.
- **The bots' voices** come from [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) by Kyutai: natural, neural voices that run on the CPU, faster than real time.

No audio goes to any server, and **speaking costs zero Claude tokens.** The bot writes its reply once, as usual, and your Mac does the talking for free.

While 🔊 is on, bots also **write for the ear**: short, conversational sentences, with no markdown, file paths or code read out. Anything you need to *see* (code, a command, a long list) goes at the end, below a line. The voice stops there, and the chat still shows everything. The bot gets this as a hidden note with each message, so your chat stays clean. You can turn it off in Settings.

In **Settings › Voice** you can:
- pick a female or male voice for each language, from about 20
- set the speed (1.3× by default, because nobody likes a slow talker)
- turn "write replies to be heard" on or off
- remove the voices to free the disk space

The one-time downloads are about 190 MB for speech-to-text, plus 8 MB for Pocket TTS and about 215 MB per language for its voices. They happen the first time you use the mic or 🔊.

### 🎨 Build-a-bot

<p align="center"><img src="docs/screenshots/bot-editor.png" alt="The bot editor with ghost, round, boxy, capsule and cloud bodies" /></p>

Pick a body (ghost first, obviously), eyes, an accessory and a colour. Then give it a brain: model, effort, permissions, working folder, browser access. Bots blink, follow your cursor, bounce when they finish and nod off when they're idle. You'll get attached. That's fine.

### 📊 Claude Code Manager: your whole history

<p align="center"><img src="docs/screenshots/session-history.png" alt="Claude Code Manager: sessions, tokens, lines of code, working time" /></p>

A dashboard of **every** Claude Code session on your machine, not only GhostTeam's: tokens by model, estimated cost, lines added and removed, languages, tests and builds, real working time (idle gaps don't count), full-text search, and a viewer with **Resume**.

Claude Code deletes old sessions after 30 days. GhostTeam keeps their stats in a small ledger, and can **archive copies** of whole conversations into your vault before they disappear.

### And also

- **🗂 Vault browser:** Markdown with `[[wikilinks]]`, PDFs, images and CSVs, plus "Open in Obsidian".
- **🔔 Notifications:** when a bot needs you, finishes in the background or writes a report. Phone pushes are optional, through ntfy.
- **🧠 Team memory:** every team has a shared `MEMORY.md` that's loaded into each member's session, plus each bot's own memory.

## House rules (the boring, important part)

GhostTeam is built to be trusted with your computer:

- **Real sessions only.** Every bot is an interactive `claude` session in a terminal. It never uses `claude -p`, stream-json or the Agent SDK.
- **You're in the loop.** Text only reaches a bot when *you* send it, or when you approve an Orchestrator request.
- **Hands off your config.** Hooks, permissions and tools are added per session (`--settings`, `--mcp-config`). `~/.claude/settings.json` is never edited, and your Claude login is never read.
- **History is read-only.** The Claude Code Manager only reads `~/.claude/projects`, and archiving makes copies.
- **No telemetry.** Nothing phones home. The only network traffic is what *you* turn on: Claude Code itself; ntfy if you enable it, which sends notification text to the ntfy server you choose; and the one-time downloads of the voice models (from Hugging Face and Kyutai's GitHub releases) when you first use voice. The Pocket TTS download is checked against its published SHA-256 before it runs.
- **Voice stays local.** Speech-to-text and the bots' voices run on your Mac. Nothing you say or hear leaves it.
- **Locked-down app.** A strict content security policy. The app can only open files in your vault and your bots' folders, and credential folders like `~/.ssh` and `~/.aws` are always off-limits.

## Getting started

**You need:** [Claude Code](https://code.claude.com/docs) installed and logged in, `git`, Node 20+, Rust (stable), and `cmake` to build whisper.cpp (`brew install cmake`). Make sure `cargo` is on your `PATH` (rustup adds `. "$HOME/.cargo/env"` to your shell profile; open a new terminal after installing).

```bash
npm install
npm run app          # builds the Rust core and opens GhostTeam
```

On first launch GhostTeam:
- finds your Claude Code installs (pick one if you have several) and your Claude profiles, like a `claude-work` alias;
- creates a vault (default `~/Documents/GhostTeam`);
- starts you with one bot, the **Orchestrator**.

Ask the Orchestrator to build the bots and teams you need, or create them yourself. It proposes them in a row you can approve in one click.

> 💡 The first time a bot opens a new folder, Claude Code asks whether you trust it. Answer once in the bot's **Console** tab.

**Platforms:** developed and tested on **macOS**. The core works on Windows and Linux, but a few niceties are macOS-only for now: the Open with IDE list, Chrome tab focusing and app icons. Voice is built for all three, but has only been tried on macOS. Bot voices need a build of Pocket TTS for your computer: Apple Silicon or Intel Macs, x86-64 or ARM Linux, and x86-64 Windows.

### Installing a release

Grab the installer for your platform from [Releases](https://github.com/Raphe-dev/GhostTeam/releases).

> **macOS:** releases aren't signed with an Apple Developer ID yet, so macOS may say GhostTeam "is damaged" or "can't be opened". Move it to Applications, then run this once in Terminal:
> ```bash
> xattr -dr com.apple.quarantine /Applications/GhostTeam.app
> ```
> The first time you press the mic, macOS asks for microphone access. If you miss that prompt (or the mic hears nothing), GhostTeam tells you, and **Settings › Voice › Open microphone settings** takes you straight to the switch.

### Handy scripts

```bash
npm run dev                    # UI only, in your browser, with a demo crew (no Rust needed) → http://localhost:1420
npm run typecheck
cd src-tauri && cargo test --lib
npx tauri build                # installers (signing needs your own certificates)
node scripts/make-icon.mjs && npx tauri icon src-tauri/icons/source.png   # re-renders the app icon set (keep in sync with ui/src/components/GhostLogo.vue)
node scripts/screenshots.mjs   # re-takes the README screenshots from the demo (with npm run dev running; ONLY=diff-panel for one)
```

## Where everything lives

```
GhostTeam/                     ← your vault (an Obsidian vault, if you like)
├─ Bots/<Name>/Bot.md          profile: look, model, effort, colour, working folder, team…
├─ Bots/<Name>/CLAUDE.md       who the bot is and how it works (imports MEMORY.md)
├─ Bots/<Name>/MEMORY.md       long-term memory the bot keeps up to date
├─ Bots/<Name>/Journal/        handoff notes between sessions
├─ Bots/<Name>/Reports/        finished work (frontmatter: status, summary) → notifications
├─ Bots/<Name>/Inbox/          messages from the Orchestrator
├─ Teams/<Team>/MEMORY.md      memory shared by everyone on the team
├─ Projects/  Schedules/  Files/  Archive/
└─ .ghostteam/                 app state: sessions, approvals, archive, ledger (Obsidian ignores it)
```

Point a bot's **working folder** at a git repo to get live diffs. Its identity and memory come from the vault either way.

<details>
<summary><b>Under the hood</b></summary>

- **`src-tauri/`:** the Rust core (Tauri 2).
  - `session`: one PTY per bot, plus transcript tailing.
  - `hooks`: a token-protected receiver on 127.0.0.1.
  - `mcp`: the Orchestrator's tools.
  - `orchestrator`: approvals.
  - `vault`, `git`, `attribution` (who changed what), `schedules`, `index` (the history indexer).
  - `voice`: the mic and local speech-to-text (whisper.cpp, Metal). `tts`: runs Pocket TTS's standalone binary as one local server per language, on 127.0.0.1.
  - The app binary doubles as the hook forwarder and the MCP server, so there are no sidecars, curl or bash.
- **`ui/`:** Vue 3, TypeScript, Tailwind v4 and Pinia. Design tokens are in `ui/src/styles/tokens.css`, the bot characters in `ui/src/components/BotCharacter.vue`.
- **`templates/vault/`:** the starter vault and bot identities.
- **`docs/adr/`:** design decisions. [PLAN.md](PLAN.md) has the full design and roadmap.

</details>

## Status

**v0.1 preview.**

**Working today:**
- bots, teams and sessions
- chat, diffs and git
- the Orchestrator and approvals
- the Team Room
- the Claude Code Manager, with its ledger and archive
- schedules and notifications
- the Chrome activity panel
- voice chat: local speech-to-text and local bot voices (Pocket TTS)

**On the roadmap:**
- per-task git worktrees
- an isolated Playwright browser
- pulling in cloud schedule results
- a nightly journal and archivist
- signed releases and an auto-updater

Contributions welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). Found a security issue? Please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.

## License

[GPL-3.0-or-later](LICENSE). You may use, modify, share and sell GhostTeam, but if you distribute it (modified or not) you must provide the full source under the same license. "Claude" and "Claude Code" are trademarks of Anthropic. GhostTeam is a community project and is not affiliated with Anthropic.

Bot voices by [Kyutai's Pocket TTS](https://github.com/kyutai-labs/pocket-tts) (MIT). Each built-in voice has its own license, listed on [kyutai/tts-voices](https://huggingface.co/kyutai/tts-voices). Speech-to-text by [whisper.cpp](https://github.com/ggerganov/whisper.cpp) (MIT) with OpenAI's Whisper model.
