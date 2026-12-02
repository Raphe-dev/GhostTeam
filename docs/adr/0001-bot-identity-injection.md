# ADR 0001 — How a bot gets its identity at launch

Status: accepted (M0 spike, Claude Code 2.1.334, macOS)

## Context
PLAN §5.3 preferred `--append-system-prompt-file <Bots/X/CLAUDE.md> --add-dir <Bots/X> --add-dir <Files>`.

## Findings
- `--append-system-prompt-file` is not available in 2.1.334; `--append-system-prompt <text>` is.
- `--add-dir <dir>` shows a **"Adding a new directory… do you trust it?" prompt on every new session** ("your answer holds for this session"). That would make every bot launch need a click.
- The folder-trust prompt for the working directory appears once per folder and persists.
- Hooks from `--settings` fire (`SessionStart`, `SessionEnd`, …) and reach GhostTeam through `hive hook` with the per-launch token.
- `permissions.allow` rules in the `--settings` file are accepted.

## Decision
- Do **not** use `--add-dir`.
- Inline the bot's `CLAUDE.md` (with `@MEMORY.md` replaced by the contents of `MEMORY.md`) into `--append-system-prompt`, re-read at every launch so memory updates apply next session.
- When the bot's working folder *is* its vault folder, Claude Code loads `CLAUDE.md` (and the `@MEMORY.md` import) natively.
- Grant vault access with per-session rules: `Read(//<vault>/**)`, `Edit(//<bot dir>/**)`, `Write(//<bot dir>/**)`.
- The project's own `CLAUDE.md` keeps loading normally.

## Consequences
- Memory edits made mid-session take effect next session (acceptable; the bot already knows what it wrote).
- Large MEMORY.md files grow the system prompt — the 200-line guideline in the templates keeps this bounded.
