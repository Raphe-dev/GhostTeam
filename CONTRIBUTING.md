# Contributing to GhostTeam

1. `npm install`, then `npm run dev` for UI-only work in a browser (demo data from `ui/src/dev/mock.ts`), or `npm run app` for the full Tauri app.
2. Rust: `cd src-tauri && cargo test`. Keep the transcript parser tolerant — unknown record types must render generically, never crash.
3. UI: `npm run typecheck`. Reuse the tokens in `ui/src/styles/tokens.css` and animation classes in `main.css` (`hv-glow`, `hv-shimmer`, `hv-orb`, …).
4. Respect the guardrails in PLAN §3: no `claude -p`, no automated typing into sessions, no edits to `~/.claude`, read-only history.
5. Record notable decisions as ADRs in `docs/adr/`.

## License

By contributing, you agree that your contributions are licensed under the [GPL-3.0-or-later](LICENSE), the same license as the project.
