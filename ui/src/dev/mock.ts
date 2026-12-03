// Browser preview mode: `npm run dev` then open http://localhost:1420 in any browser.
// Mocks the Tauri bridge with demo data so UI work doesn't need the Rust app. Dev builds only.
const cbs = new Map<number, (x: any) => void>()
const listeners = new Map<string, number[]>()
let nextId = 1
const now = Date.now()
const iso = (msAgo: number) => new Date(now - msAgo).toISOString()

// the demo change shown in the Diff panel (and the README screenshot)
const storeCode = "import { defineStore } from 'pinia'\nimport { applyTheme, type Theme } from '@/lib/theme'\n\nconst saved = localStorage.getItem('theme') as Theme | null\nconst media = window.matchMedia('(prefers-color-scheme: dark)')\n\nexport const useSettings = defineStore('settings', {\n  state: () => ({\n    language: 'en',\n    theme: saved ?? ('system' as Theme),\n    reducedMotion: false,\n  }),\n  getters: {\n    isDark: s => s.theme === 'dark' || (s.theme === 'system' && media.matches),\n  },\n  actions: {\n    setTheme(t: Theme) {\n      this.theme = t\n      localStorage.setItem('theme', t)\n      applyTheme(this.isDark)\n    },\n    toggleMotion() {\n      this.reducedMotion = !this.reducedMotion\n    },\n  },\n})\n\n// follow the OS when the theme is \"system\"\nmedia.addEventListener('change', () => applyTheme(useSettings().isDark))\n"
const storeDiff = "@@ -1,16 +1,29 @@\n import { defineStore } from 'pinia'\n-import type { Theme } from '@/lib/theme'\n+import { applyTheme, type Theme } from '@/lib/theme'\n+\n+const saved = localStorage.getItem('theme') as Theme | null\n+const media = window.matchMedia('(prefers-color-scheme: dark)')\n \n export const useSettings = defineStore('settings', {\n   state: () => ({\n     language: 'en',\n-    theme: 'system' as Theme,\n-    legacyTheme: undefined,\n+    theme: saved ?? ('system' as Theme),\n+    reducedMotion: false,\n   }),\n+  getters: {\n+    isDark: s => s.theme === 'dark' || (s.theme === 'system' && media.matches),\n+  },\n   actions: {\n     setTheme(t: Theme) {\n       this.theme = t\n-      document.documentElement.dataset.theme = t\n+      localStorage.setItem('theme', t)\n+      applyTheme(this.isDark)\n+    },\n+    toggleMotion() {\n+      this.reducedMotion = !this.reducedMotion\n     },\n   },\n })\n+\n+// follow the OS when the theme is \"system\"\n+media.addEventListener('change', () => applyTheme(useSettings().isDark))\n"

const bot = (name: string, avatar: string, color: string, role: string, extra: any = {}) => ({
  id: name, dir: `/demo/GhostTeam/Bots/${name}`, description: role, resolved_cwd: '/Users/demo/code/acme-app', has_session: true,
  profile: { name, role, avatar, color, model: 'opus', effort: 'high', permission_mode: 'default', chrome: false, orchestrator: false, projects: [], cwd: '/Users/demo/code/acme-app', ...extra },
})
const bots = [
  bot('Orchestrator', '👻', '#C678DD', 'Team lead — plans work, briefs bots, collects results', { orchestrator: true, character: { body: 'ghost', eyes: 'dots', accessory: 'headset' } }),
  bot('Coder', '🛠️', '#61AFEF', 'Implements features and fixes in your repos', { team: 'PixelForge', character: { body: 'boxy', eyes: 'pixel', accessory: 'antenna' }, add_dirs: ['/Users/demo/code/design-system'] }),
  bot('Researcher', '🔭', '#98C379', 'Researches the web and your files, writes briefs', { team: 'Personal', chrome: true, model: 'sonnet', character: { body: 'cloud', eyes: 'dots', accessory: 'sprout' } }),
  bot('Reviewer', '🔍', '#56B6C2', 'Reviews diffs for bugs, security and clarity', { team: 'PixelForge', character: { body: 'capsule', eyes: 'oval', accessory: 'glasses' } }),
  bot('Ops', '📡', '#E5C07B', 'Daily briefs, scheduled checks and housekeeping', { team: 'PixelForge', model: 'sonnet', character: { body: 'tv', eyes: 'visor', accessory: 'twin' } }),
  bot('Muse', '🎨', '#F472B6', 'Writes the newsletter, menus and social posts', { team: 'Moonbeam', model: 'sonnet', chrome: true, cwd: '/Users/demo/Bakery', character: { body: 'egg', eyes: 'heart', accessory: 'sprout' } }),
  bot('Ledger', '📒', '#E5A50A', 'Keeps the books, chases invoices, flags odd costs', { team: 'Moonbeam', model: 'sonnet', cwd: '/Users/demo/Bakery/finance', character: { body: 'hex', eyes: 'oval', accessory: 'glasses' } }),
  bot('Butler', '🎩', '#A78BFA', 'Errands: trips, bills, reminders and the weekly plan', { team: 'Personal', model: 'haiku', chrome: true, cwd: '/Users/demo/Personal', character: { body: 'ghost', eyes: 'sleepy', accessory: 'ears' } }),
]
for (const b of bots) if (b.profile.cwd && !b.profile.cwd.includes('acme')) b.resolved_cwd = b.profile.cwd
const L = (o: any) => JSON.stringify(o)
const coderLines = [
  L({ type: 'user', uuid: 'u1', timestamp: iso(300e3), message: { role: 'user', content: 'Add a dark-mode toggle to the settings page and persist it.' } }),
  L({ type: 'assistant', uuid: 'a1', timestamp: iso(290e3), message: { id: 'm1', model: 'claude-opus-5-5', content: [{ type: 'thinking', thinking: '' }], usage: { input_tokens: 10, output_tokens: 40, cache_read_input_tokens: 42000 } } }),
  L({ type: 'assistant', uuid: 'a2', timestamp: iso(280e3), message: { id: 'm1', model: 'claude-opus-5-5', content: [{ type: 'text', text: "I'll look at how settings are stored first, then add the toggle." }] } }),
  L({ type: 'assistant', uuid: 'a3', timestamp: iso(270e3), message: { id: 'm2', model: 'claude-opus-5-5', content: [{ type: 'tool_use', id: 't1', name: 'Grep', input: { pattern: 'useSettings' } }] } }),
  L({ type: 'user', uuid: 'u2', timestamp: iso(268e3), message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't1', content: 'src/settings/store.ts\nsrc/pages/Settings.vue' }] } }),
  L({ type: 'assistant', uuid: 'a4', timestamp: iso(260e3), message: { id: 'm3', model: 'claude-opus-5-5', content: [{ type: 'tool_use', id: 't2', name: 'TodoWrite', input: { todos: [{ content: 'Add theme to settings store', status: 'completed' }, { content: 'Toggle component on Settings page', status: 'in_progress' }, { content: 'Run tests', status: 'pending' }] } }] } }),
  L({ type: 'assistant', uuid: 'a5', timestamp: iso(250e3), message: { id: 'm4', model: 'claude-opus-5-5', content: [{ type: 'tool_use', id: 't3', name: 'Edit', input: { file_path: '/Users/demo/code/acme-app/src/settings/store.ts', old_string: "  language: 'en',", new_string: "  language: 'en',\n  theme: (localStorage.getItem('theme') ?? 'system') as Theme," } }] } }),
  L({ type: 'user', uuid: 'u3', timestamp: iso(248e3), message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: 't3', content: 'ok' }] } }),
  L({ type: 'assistant', uuid: 'a6', timestamp: iso(240e3), message: { id: 'm5', model: 'claude-opus-5-5', content: [{ type: 'text', text: 'The store now has a `theme` field persisted to **localStorage**. Next I\'m wiring the toggle into `Settings.vue`:\n\n```ts\nconst theme = computed({\n  get: () => settings.theme,\n  set: v => settings.setTheme(v),\n})\n```' }] } }),
  L({ type: 'assistant', uuid: 'a7', timestamp: iso(230e3), message: { id: 'm6', model: 'claude-opus-5-5', content: [{ type: 'tool_use', id: 't4', name: 'Bash', input: { command: 'npm test -- settings', description: 'Run settings tests' } }] } }),
  L({ type: 'ai-title', aiTitle: 'Dark-mode toggle on Settings' }),
  L({ type: 'cost-state', totalCostUSD: 1.84 }),
]
const day = (i: number) => { const d = new Date(now - i * 86400e3); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}` }
const ccSessions = Array.from({ length: 80 }, (_, i) => {
  const proj = ['/Users/demo/code/acme-app', '/Users/demo/code/api', '/Users/demo/notes', '/Users/demo/code/game'][i % 4]
  const days: any = {}
  const d = Math.floor(i * 1.4)
  days[day(d)] = { 'claude-opus-5-5': { input: 4000, output: 9000 + (i * 977) % 20000, cache_read: 400000, cache_write: 30000 + (i * 3137) % 60000 }, ...(i % 3 ? {} : { 'claude-sonnet-5-5': { input: 2000, output: 6000, cache_read: 90000, cache_write: 20000 } }) }
  return { id: `sess-${i}`, path: `/x/${i}.jsonl`, project: proj, project_dir: proj, size: 1, subagents: i % 5 === 0 ? 2 : 0, bot: i % 7 === 0 ? 'Coder' : i % 9 === 4 ? 'Ops' : null,
    first_ts: iso(d * 86400e3 + 3600e3), last_ts: iso(d * 86400e3), title: ['Fix flaky auth test', 'Add CSV export', 'Refactor router', 'Write weekly brief', 'Investigate memory leak'][i % 5], first_prompt: 'Please look at…',
    branch: 'main', cost_usd: 0.4 + (i % 9) * 0.7, user_msgs: 5, assistant_msgs: 30, tokens: { input: 4000, output: 12000, cache_read: 400000, cache_write: 50000 },
    by_model: days[day(d)], tools: { Bash: 12 + i % 9, Read: 20, Edit: 8 + i % 4, Grep: 6, 'mcp__claude-in-chrome__navigate': i % 4 }, files: [], days, hours: { [String(9 + (i % 10))]: 3 },
    // ~40–100 min of activity on the session's day, sessions on the same day overlap a little
    active_slots: (() => { const start = Math.floor((Date.parse(iso(d * 86400e3)) - 3600e3) / 300e3) - (i % 3) * 4; return Array.from({ length: 8 + (i * 7) % 12 }, (_, k) => start + k) })(),
    busy_ms: (25 + (i * 13) % 50) * 60e3,
    // older than Claude Code's 30-day cleanup: kept by GhostTeam (some with an archived copy)
    ...(d > 30 ? { gone: true, archived: i % 3 === 0 ? 'yes' : undefined } : {}),
    code: (() => {
      const add = 40 + (i * 53) % 400, rem = 10 + (i * 31) % 120
      const ext = proj.includes('notes') ? 'md' : proj.includes('api') ? 'rs' : proj.includes('game') ? 'ts' : 'vue'
      const f = `${proj}/src/${['store', 'router', 'App', 'auth', 'csv'][i % 5]}.${ext}`
      return { lines: { added: add, removed: rem }, edits: 6 + i % 9, edit_errors: i % 6 === 0 ? 1 : 0, files_created: i % 3,
        by_ext: { [ext]: { added: Math.round(add * 0.8), removed: rem }, md: { added: Math.round(add * 0.2), removed: 0 } },
        days: { [day(d)]: { added: add, removed: rem } }, file_edits: { [f]: 3 + i % 5, [`${proj}/README.md`]: 1 },
        commands: 12 + i % 9, command_errors: i % 4 === 0 ? 2 : 0, tests: 2 + i % 3, test_errors: i % 5 === 0 ? 1 : 0, builds: 1 + i % 2, build_errors: i % 9 === 0 ? 1 : 0,
        commits: i % 2, pushes: i % 6 === 0 ? 1 : 0, prs: i % 12 === 0 ? 1 : 0, reads: 20 + i % 10 }
    })() }
})

const state = {
  prompts: [
    { id: 'pr1', bot: 'Reviewer', tool: 'Bash', ts: now - 30e3, summary: 'Run the test suite',
      input: { command: 'cargo test --manifest-path src-tauri/Cargo.toml hooks::', description: 'Run the hook tests' },
      suggestions: [{ type: 'addRules', behavior: 'allow', destination: 'localSettings', rules: [{ toolName: 'Bash', ruleContent: 'cargo test:*' }] }] },
    { id: 'pr2', bot: 'Researcher', tool: 'AskUserQuestion', ts: now - 10e3, summary: null,
      input: { questions: [{ question: 'Which sync engine should the brief focus on?', header: 'Scope', multiSelect: false, options: [
        { label: 'Automerge', description: 'CRDT documents, great for rich text' }, { label: 'ElectricSQL', description: 'Postgres sync, relational data' },
        { label: 'Both', description: 'Side-by-side comparison' }] }] } },
  ],
  vault: '/Users/demo/Documents/GhostTeam', ntfy_topic: null, claude_bin: '/usr/local/bin/claude', claude_home: '/Users/demo/.claude', hook_port: 1234, platform: 'macos',
  statuses: [
    { bot: 'Coder', status: 'working', detail: 'Run settings tests', tool: 'Bash', since: now - 312e3 },
    { bot: 'Researcher', status: 'working', detail: 'https://docs.example.com/sync', tool: 'mcp__claude-in-chrome__navigate', since: now - 95e3 },
    { bot: 'Reviewer', status: 'needs_you', detail: 'Claude needs your permission to use Bash', since: now - 40e3 },
    { bot: 'Orchestrator', status: 'idle', since: now - 600e3 },
    { bot: 'Muse', status: 'working', detail: 'Drafting the winter menu newsletter', tool: 'Write', since: now - 140e3 },
    { bot: 'Ledger', status: 'limited', detail: '5-hour limit · resets 12:40pm (America/Toronto)', since: now - 1800e3 },
  ],
  sessions: ['Coder', 'Researcher', 'Reviewer', 'Orchestrator', 'Muse', 'Ledger'].map(b => ({ id: b, bot: b, session_id: 's-' + b, cwd: '/Users/demo/code/acme-app', started: now - 900e3, alive: true })),
  approvals: [{ id: 'ap1', ts: now - 120e3, kind: 'start_bot', from: 'Orchestrator', bot: 'Reviewer', title: 'Start 🔍 Reviewer', status: 'pending', extra: null,
    body: '**Goal:** review Coder’s dark-mode change on branch `ghostteam/coder/dark-mode`.\n\n- Focus on persistence edge cases (SSR, private mode)\n- Write the report to `Reports/2026-12-01-dark-mode-review.md`' }],
  feed: [
    { id: 'f1', ts: now - 900e3, kind: 'status', bot: 'Coder', title: 'Coder started a new session' },
    { id: 'f2', ts: now - 600e3, kind: 'update', bot: 'Orchestrator', title: 'Plan for dark mode', body: '1. **Coder** implements the toggle\n2. **Reviewer** checks it\n3. **Ops** adds a visual regression check to the daily brief' },
    { id: 'f3', ts: now - 300e3, kind: 'report', bot: 'Researcher', title: 'New report: 2026-12-01-sync-engines.md', body: 'Compared 6 local-first sync engines; recommend Automerge for docs, ElectricSQL for relational.', link: 'Bots/Researcher/Reports/2026-12-01-sync-engines.md' },
    { id: 'f5', ts: now - 1500e3, kind: 'report', bot: 'Ledger', title: 'New report: 2026-12-01-november-books.md', body: 'November closed: revenue up 12%, flour costs up 18%. Two invoices overdue.', link: 'Bots/Ledger/Reports/2026-12-01-november-books.md' },
    { id: 'f6', ts: now - 140e3, kind: 'status', bot: 'Muse', title: 'Muse started a new session' },
    { id: 'f4', ts: now - 40e3, kind: 'status', bot: 'Reviewer', title: 'Reviewer needs you', body: 'Claude needs your permission to use Bash' },
  ],
}
const reports = [
  { bot: 'Researcher', folder: 'Reports', name: '2026-12-01-sync-engines.md', path: 'Bots/Researcher/Reports/2026-12-01-sync-engines.md', modified: now - 300e3, meta: { status: 'done', summary: 'Compared 6 local-first sync engines; recommend Automerge for docs, ElectricSQL for relational.' }, excerpt: '' },
  { bot: 'Ledger', folder: 'Reports', name: '2026-12-01-november-books.md', path: 'Bots/Ledger/Reports/2026-12-01-november-books.md', modified: now - 1500e3, meta: { status: 'done', summary: 'November closed: revenue up 12%, flour costs up 18%. Two invoices overdue.' }, excerpt: '' },
  { bot: 'Ops', folder: 'Reports', name: '2026-12-01-daily-brief.md', path: 'Bots/Ops/Reports/2026-12-01-daily-brief.md', modified: now - 4 * 3600e3, meta: { status: 'done', summary: 'All clear: CI green on 3 repos, 2 dependency updates available.' }, excerpt: '' },
]

const mockSid: Record<string, string> = {}
let mockTeams = [
  { id: 'PixelForge', name: 'Pixel Forge', order: 1, dir: '/Users/demo/GhostTeam/Teams/PixelForge' },
  { id: 'Moonbeam', name: 'Moonbeam Bakery', order: 2, dir: '/Users/demo/GhostTeam/Teams/Moonbeam' },
  { id: 'Personal', name: 'Personal', order: 3, dir: '/Users/demo/GhostTeam/Teams/Personal' },
]
const handlers: Record<string, (a: any) => any> = {
  get_state: () => state,
  list_bots: () => bots,
  list_reports: () => reports,
  read_transcript: ({ bot }) => ({ session_id: 's-' + bot, path: null, lines: bot === 'Coder' ? coderLines : [] }),
  claude_installs: () => [{ path: '/Users/demo/.local/bin/claude', version: '2.1.334 (Claude Code)' }, { path: '/opt/homebrew/bin/claude', version: '2.1.300 (Claude Code)' }],
  set_claude_bin: () => null,
  claude_profiles: () => [{ name: 'claude', dir: '/Users/demo/.claude', default: true, active: true }, { name: 'claude-work', dir: '/Users/demo/.claude-work', default: false, active: false }],
  set_claude_profile: () => null,
  voice_status: () => ({ model_ready: true, downloading: false, downloaded: 0, total: 190085487, recording: false }),
  voice_download: () => null, voice_start: () => null,
  voice_stop: () => ({ text: 'Create a team for my landing page', lang: 'en', blocked: false }),
  open_mic_settings: () => null,
  tts_status: () => ({ available: true, installed: false, installing: false, models: [], running: [], disk_bytes: 0 }),
  tts_install: () => null, set_spoken_bots: () => null, limits_state: () => [true, [{ bot: 'Ledger', text: '5-hour limit · resets 12:40pm (America/Toronto)', reset_at: Date.now() + 47 * 60e3, cc_auto: true }]], set_auto_continue: () => null, tts_prepare: () => null, tts_remove: () => null,
  tts_speak: () => { throw new Error('no Pocket TTS in the browser preview') },
  env_check: () => [{ id: 'claude', label: 'Claude Code CLI', ok: true, detail: '2.1.334', optional: false }],
  git_status: () => ({ is_repo: true, root: '/Users/demo/code/acme-app', branch: 'ghostteam/coder/dark-mode', ahead: 1, behind: 0, added: 47, removed: 8,
    files: [{ path: 'src/settings/store.ts', status: 'modified', staged: false, added: 17, removed: 4 }, { path: 'src/pages/Settings.vue', status: 'modified', staged: false, added: 26, removed: 4 }, { path: 'src/components/ThemeToggle.vue', status: 'untracked', staged: false, added: 4, removed: 0 }, { path: 'README.md', status: 'modified', staged: true, added: 3, removed: 1 }, { path: 'src/legacy/oldTheme.ts', status: 'deleted', staged: false, added: 0, removed: 22 }] }),
  git_attribution: () => ({
    'src/settings/store.ts': [{ kind: 'bot', bot: 'Coder', edits: 3, last: Date.now() - 240e3, shell: false }],
    'src/pages/Settings.vue': [{ kind: 'manual', edits: 0, last: Date.now() - 60e3, shell: false }, { kind: 'bot', bot: 'Coder', edits: 5, last: Date.now() - 300e3, shell: false }],
    'src/components/ThemeToggle.vue': [{ kind: 'bot', bot: 'Reviewer', edits: 1, last: Date.now() - 120e3, shell: false }],
    'README.md': [{ kind: 'claude', session: 'x', cwd: '/Users/demo/code/acme-app', edits: 2, last: Date.now() - 3600e3, shell: false }],
    'src/legacy/oldTheme.ts': [{ kind: 'manual', edits: 0, last: 0, shell: false }],
  }),
  git_diff: ({ file }: any) => (file === 'src/settings/store.ts' ? storeDiff : "@@ -10,6 +10,8 @@ export const useSettings = defineStore('settings', {\n   state: () => ({\n     language: 'en',\n+    theme: (localStorage.getItem('theme') ?? 'system') as Theme,\n+    reducedMotion: false,\n-    legacyTheme: undefined,\n   }),\n"),
  read_file: ({ path }) => `# ${path.split('/').pop()}\n\n## About the user\n- Prefers small PRs\n- Uses **pnpm** and Vitest\n\n## Lessons learned\n- [[acme-app]] settings live in \`src/settings/store.ts\``,
  vault_tree: () => [{ name: 'Bots', path: 'Bots', dir: true, size: 0, modified: now, children: bots.map(b => ({ name: b.id, path: 'Bots/' + b.id, dir: true, size: 0, modified: now, children: [{ name: 'MEMORY.md', path: `Bots/${b.id}/MEMORY.md`, dir: false, size: 1, modified: now, children: [] }] })) }, { name: 'Welcome.md', path: 'Welcome.md', dir: false, size: 1, modified: now, children: [] }],
  vault_abs: ({ path }) => '/demo/' + path,
  list_schedules: () => [{ id: 'ops-brief', source: 'vault', path: 'Schedules/ops-brief.md', meta: { title: 'Morning brief', bot: '[[Ops]]', kind: 'local', cron: 'weekdays 8:00', status: 'active' }, body: '```text\nhive-bot: Ops\nWrite the brief\n```' }],
  cc_index: () => ({ sessions: ccSessions, cleanup_days: 30, took_ms: 38 }),
  cc_search: () => [],
  cc_read: () => coderLines,
  fs_list: ({ dir }: any) => {
    const root = '/Users/demo/code/acme-app'
    const e = (name: string, d = false, size = 1200) => ({ name, path: `${dir}/${name}`, dir: d, size, modified: Date.now() - 3600e3 })
    if (dir === root) return [e('docs', true), e('src', true), e('README.md', false, 2400), e('package.json', false, 900), e('logo.svg', false, 600)]
    if (dir.endsWith('/docs')) return [e('architecture.md', false, 5300), e('roadmap.md', false, 1800)]
    if (dir.endsWith('/src')) return [e('settings', true), e('main.ts', false, 400)]
    return [e('store.ts'), e('Settings.vue')]
  },
  fs_read: ({ path }: any) => {
    const base = { path, size: 2400, modified: Date.now() - 600e3 }
    if (path.endsWith('.svg')) return { ...base, kind: 'image', data_url: 'data:image/svg+xml;base64,' + btoa('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><circle cx="60" cy="60" r="50" fill="#C678DD"/></svg>') }
    if (path.endsWith('.md')) return { ...base, kind: 'text', text: '# Acme app\n\nA small demo app.\n\n## Getting started\n\n- `npm install`\n- `npm run dev`\n\n> Settings live in **localStorage**.\n\n| Key | Default |\n|---|---|\n| theme | system |\n' }
    if (path.endsWith('settings/store.ts')) return { ...base, kind: 'text', text: storeCode }
    return { ...base, kind: 'text', text: 'export const settings = defineStore({\n  state: () => ({\n    language: "en",\n    theme: "system",\n  }),\n})\n' }
  },
  list_editors: () => [{ name: 'Cursor', path: '/Applications/Cursor.app', icon: null }, { name: 'PhpStorm', path: '/Applications/PhpStorm.app', icon: null }, { name: 'WebStorm', path: '/Applications/WebStorm.app', icon: null }],
  open_path: ({ path }: any) => { console.log('[mock] open', path) },
  open_with: ({ path, app }: any) => { console.log('[mock] open with', app ?? '(picker)', path); return app ?? '/Applications/Cursor.app' },
  focus_chrome_tab: (a: any) => { console.log('[mock] focus chrome', JSON.stringify(a)) },
  usage_probe: async () => { await new Promise(r => setTimeout(r, 1500)); return ['  Current session', '  ████████████                         24% used', '  Resets 3:49am (America/Toronto)', '', '  Current week (all models)', '  ███████████████████████████████████▌ 91% used', '  Resets Dec 2 at 7:59am (America/Toronto)'].join('\r\n') },
  usage_set_limits: ({ limits }: any) => { console.log('[mock] limits', JSON.stringify(limits)) },
  usage_state: () => ({
    limits: { five_hour: { used_percentage: 37, resets_at: Math.floor(Date.now() / 1000) + 2 * 3600 + 14 * 60 }, seven_day: { used_percentage: 82, resets_at: Math.floor(Date.now() / 1000) + 3 * 86400 + 5 * 3600 }, other: {}, updated: Date.now() - 95e3, from: 'Coder' },
    sessions: {
      Coder: { bot: 'Coder', session_id: 's1', model: 'Opus 5.5', effort: 'high', cost_usd: 1.84, duration_ms: 46 * 60e3, api_duration_ms: 18 * 60e3, lines_added: 142, lines_removed: 37, context_used_pct: 41, context_tokens: 410000, context_size: 1000000, cache_warm: true, cache_expires_at: Math.floor(Date.now() / 1000) + 2400, cache_hit_ratio: 0.93, updated: Date.now() - 4e3 },
      Orchestrator: { bot: 'Orchestrator', session_id: 's2', model: 'Opus 5.5', effort: 'medium', cost_usd: 0.42, duration_ms: 12 * 60e3, api_duration_ms: 3 * 60e3, lines_added: 0, lines_removed: 0, context_used_pct: 8, context_tokens: 80000, context_size: 1000000, cache_warm: false, cache_expires_at: Math.floor(Date.now() / 1000) - 600, cache_hit_ratio: 0.71, updated: Date.now() - 50e3 },
    },
  }),
  folder_info: ({ path }) => ({ path, name: path.split('/').filter(Boolean).pop() ?? path, exists: true,
    claude_md: path.includes('Bots/') ? [] : [path + '/CLAUDE.md', '/Users/demo/CLAUDE.md'], has_dot_claude: !path.includes('Bots/'),
    git_branch: path.includes('Bots/') ? null : 'ghostteam/coder/dark-mode' }),
  save_bot: ({ id, profile, description }) => {
    const b = bots.find((x: any) => x.id === id)
    if (!b) throw 'no bot'
    b.profile = profile; b.description = description
    b.resolved_cwd = profile.cwd || '/Users/demo/GhostTeam/Bots/' + id
    return b
  },
  send_prompt: ({ id, text }) => {
    console.log('[mock] send', id, text)
    // pretend the bot works on it for a few seconds
    setTimeout(() => emit('bot-status', { bot: id, status: 'working', tool: 'Write', detail: 'Journal/handoff.md', since: Date.now() }), 300)
    setTimeout(() => emit('bot-status', { bot: id, status: 'idle', since: Date.now() }), 3500)
  },
  context_window: () => new Promise(r => setTimeout(() => r({ model: 'opus', window: 400000, buffer: 33000, explicit: false, checked: Date.now() }), 900)),
  list_teams: () => mockTeams,
  create_team: ({ name }) => { const t = { id: name, name, order: mockTeams.length + 1, dir: '/Users/demo/GhostTeam/Teams/' + name }; mockTeams = [...mockTeams, t]; return t },
  save_team: ({ id, name, order }) => { mockTeams = mockTeams.map(t => (t.id === id ? { ...t, name, order } : t)); return mockTeams.find(t => t.id === id) },
  delete_team: ({ id }) => { mockTeams = mockTeams.filter(t => t.id !== id) },
  bot_sessions: ({ id }) => ({ current: mockSid[id] ?? 's-' + id, history: ccSessions.filter(s => s.bot === id).map(s => s.id), handoff: id === 'Coder' ? '2026-12-01-1730-handoff.md' : null }),
  start_bot: ({ id, opts }) => {
    const sid = opts?.session ?? (opts?.fresh ? `fresh-${Date.now()}` : mockSid[id] ?? 's-' + id)
    mockSid[id] = sid
    const info = { id, bot: id, session_id: sid, cwd: '/Users/demo/code/acme-app', started: Date.now(), alive: true }
    setTimeout(() => { emit('session', info); emit('bot-status', { bot: id, status: 'idle', since: Date.now() }) }, 900)
    return info
  },
  stop_session: ({ id }) => {
    setTimeout(() => { emit('session', { id, bot: id, session_id: mockSid[id] ?? 's-' + id, cwd: '/Users/demo/code/acme-app', started: now, alive: false }); emit('bot-status', { bot: id, status: 'stopped', since: Date.now() }) }, 400)
  },
  answer_prompt: ({ id, decision }) => { console.log('[mock] answer', id, JSON.stringify(decision)); const p = state.prompts.find((x: any) => x.id === id); setTimeout(() => emit('prompt-done', { id, bot: p?.bot }), 50) },
  pty_snapshot: () => '\x1b[38;5;141m✻\x1b[0m Welcome to Claude Code\r\n\r\n> Add a dark-mode toggle…\r\n',
}

;(window as any).__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
  transformCallback(cb: (x: any) => void) { const id = nextId++; cbs.set(id, cb); return id },
  unregisterCallback(id: number) { cbs.delete(id) },
  convertFileSrc: (p: string) => p,
  async invoke(cmd: string, args: any) {
    if (cmd === 'plugin:event|listen') { const l = listeners.get(args.event) ?? []; l.push(args.handler); listeners.set(args.event, l); return args.handler }
    if (cmd.startsWith('plugin:')) return null
    const h = handlers[cmd]
    if (!h) return null
    const r = h(args ?? {})
    return r instanceof Promise ? r.then(v => structuredClone(v)) : structuredClone(r)
  },
}
;(window as any).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }

export function emit(event: string, payload: any) {
  for (const id of listeners.get(event) ?? []) cbs.get(id)?.({ event, id, payload })
}
// keep the Coder's tool label moving so the thinking animation is visible
const steps = [['Bash', 'Run settings tests'], ['Read', 'pages/Settings.vue'], ['Edit', 'components/ThemeToggle.vue'], ['Grep', 'prefers-color-scheme']]
let k = 0
setInterval(() => { const [tool, detail] = steps[k++ % steps.length]; emit('bot-status', { bot: 'Coder', status: 'working', tool, detail, since: now - 312e3 }) }, 3500)
;(window as any).hiveEmit = emit
setInterval(() => {
  emit('bot-status', { bot: 'Orchestrator', status: 'working', tool: null, detail: null, since: Date.now() })
  setTimeout(() => emit('bot-status', { bot: 'Orchestrator', status: 'idle', since: Date.now() }), 5000)
}, 14000)

setTimeout(() => {
  const t = Date.now()
  emit('hook-event', { bot: 'Researcher', event: 'PreToolUse', tool: 'mcp__claude-in-chrome__navigate', input: { tabId: 1834, url: 'https://docs.example.com/sync' }, ts: t - 300e3 })
  emit('hook-event', { bot: 'Researcher', event: 'PreToolUse', tool: 'mcp__claude-in-chrome__get_page_text', input: { tabId: 1834 }, ts: t - 200e3 })
  emit('hook-event', { bot: 'Researcher', event: 'PreToolUse', tool: 'mcp__claude-in-chrome__navigate', input: { tabId: 1840, url: 'https://electric-sql.com/docs' }, ts: t - 60e3 })
}, 800)
