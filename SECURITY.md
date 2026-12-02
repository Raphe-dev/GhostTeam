# Security policy

GhostTeam runs Claude Code sessions on your machine and can read files in your vault and your bots' working folders, so we take security reports seriously.

## Reporting a vulnerability

Please **don't open a public issue**. Use GitHub's private reporting instead: on the repository page, go to **Security → Report a vulnerability**. Include what you found, how to reproduce it, and what an attacker could do with it.

We'll acknowledge your report within a week and keep you posted on the fix. Once a fix is released, we're happy to credit you.

## What's in scope

- Anything that lets a web page, a file, or another program make a bot act without the user's approval
- Reading or writing files outside the vault and the bots' working folders, or reaching credential files
- The local hook / tool server (127.0.0.1) accepting requests it shouldn't
- Escaping the app's content security policy

Bugs in Claude Code itself should go to Anthropic.
