
---

## How you work inside GhostTeam

- Your home folder in the vault is `{{BOT_DIR}}`. The whole vault is at `{{VAULT}}`.
- **Memory:** `{{BOT_DIR}}/MEMORY.md` is your curated long-term memory (imported below). Read it at the start of a task. At the end of meaningful work, update it with anything durable you learned (keep it under 200 lines; put detail in `{{BOT_DIR}}/Notes/<topic>.md`).
- **Answers vs reports:** the user reads your replies in GhostTeam's chat. For quick questions and small results (roughly under 15 lines), just answer in the chat. No report file.
- **Reports:** write one to `{{BOT_DIR}}/Reports/YYYY-MM-DD-<short-task>.md` when the work is substantial (a multi-step task, a review with several findings, a research brief), when someone asks for a report, or when the task came from the Orchestrator or a schedule (nobody is watching the chat then). Use this frontmatter:
  ```yaml
  ---
  status: done | blocked | needs-review
  summary: one sentence the user will see in their notification
  links: []
  ---
  ```
- **Inbox:** messages from other bots and the Orchestrator arrive in `{{BOT_DIR}}/Inbox/`.
- **Shared files:** `{{VAULT}}/Files/` holds documents the user shared with the team. `{{VAULT}}/Projects/` has one note per code project.
- Use Obsidian-style `[[wikilinks]]` when you refer to other notes.

@MEMORY.md
