import { invoke } from '@tauri-apps/api/core'

export type Status = 'stopped' | 'starting' | 'idle' | 'working' | 'needs_you' | 'limited'
/** A bot stopped at a plan usage limit */
export interface LimitHit { bot: string; text: string; reset_at: number | null; cc_auto: boolean }

export interface BotProfile {
  name: string
  role: string
  avatar: string
  color: string
  model?: string | null
  effort?: string | null
  /** dock bounce + notification when a task finishes (default on) */
  notify?: boolean
  /** id of the team (folder in Teams/) this bot belongs to */
  team?: string | null
  permission_mode?: string | null
  chrome: boolean
  orchestrator: boolean
  cwd?: string | null
  /** more folders the bot can work in (besides its working folder and its own vault folder) */
  add_dirs?: string[]
  projects: string[]
  character?: { body?: string; eyes?: string; accessory?: string } | null
  [k: string]: unknown
}
/** A group of bots (Teams/<id>/) with a shared MEMORY.md. */
export interface Team { id: string; name: string; order: number; dir: string }
/** How full a conversation can get before Claude Code compacts it, as read from /context on this machine. */
export interface ContextWindow { model: string; window: number; buffer: number | null; explicit: boolean; checked: number }
/** A bot's Claude Code sessions: the current one and earlier ones (newest first). */
export interface BotSessions { current: string | null; history: string[]; handoff: string | null }
export interface Bot {
  id: string
  dir: string
  profile: BotProfile
  description: string
  resolved_cwd: string
  has_session: boolean
}
export interface BotStatus {
  bot: string
  status: Status
  detail?: string | null
  tool?: string | null
  since: number
  session_id?: string | null
}
export interface SessionInfo {
  id: string
  bot?: string | null
  session_id: string
  cwd: string
  started: number
  alive: boolean
}
export interface FeedItem {
  id: string
  ts: number
  kind: 'update' | 'approval' | 'status' | 'report' | 'message' | 'system'
  bot?: string | null
  title: string
  body?: string | null
  link?: string | null
}
export interface Approval {
  id: string
  ts: number
  kind: 'start_bot' | 'send_message' | 'create_bot'
  from: string
  bot: string
  title: string
  body: string
  extra: any
  status: 'pending' | 'approved' | 'denied'
}
export interface Prompt { id: string; bot: string; tool: string; input: any; summary?: string | null; suggestions?: any[]; ts: number }
export interface FsEntry { name: string; path: string; dir: boolean; size: number; modified: number }
export interface FileView { path: string; kind: 'text' | 'image' | 'binary' | 'too_large'; text?: string | null; data_url?: string | null; size: number; modified: number }
export interface Limit { used_percentage: number; resets_at?: number | null; resets_text?: string | null }
export interface Limits { five_hour?: Limit | null; seven_day?: Limit | null; other: Record<string, Limit>; updated: number; from: string }
export interface SessionStat {
  bot: string; session_id: string; model?: string | null; effort?: string | null; cost_usd: number; duration_ms: number; api_duration_ms: number
  lines_added: number; lines_removed: number; context_used_pct?: number | null; context_tokens?: number | null; context_size?: number | null
  cache_warm?: boolean | null; cache_expires_at?: number | null; cache_hit_ratio?: number | null; updated: number
}
export interface Usage { limits?: Limits | null; sessions: Record<string, SessionStat> }
export type Decision = { behavior: 'allow'; updatedInput?: any; updatedPermissions?: any[] } | { behavior: 'deny'; message?: string; interrupt?: boolean } | null
export interface AppState {
  vault: string | null
  ntfy_topic: string | null
  claude_bin: string | null
  claude_home: string
  hook_port: number
  statuses: BotStatus[]
  sessions: SessionInfo[]
  approvals: Approval[]
  feed: FeedItem[]
  prompts: Prompt[]
  platform: string
}
export interface ClaudeProfile { name: string; dir: string; default: boolean; active: boolean }
export interface ClaudeInstall { path: string; version: string | null }
export interface Check { id: string; label: string; ok: boolean; detail: string; optional: boolean; help?: string }
export interface Entry { name: string; path: string; dir: boolean; size: number; modified: number; children: Entry[] }
export interface Report { bot: string; folder: string; name: string; path: string; modified: number; meta: any; excerpt: string }
export interface Schedule { id: string; source: 'vault' | 'desktop'; path: string; meta: any; body: string }
export interface FileChange { path: string; status: string; staged: boolean; added: number; removed: number }
export interface GitStatus { is_repo: boolean; root: string; branch: string; ahead: number; behind: number; files: FileChange[]; added: number; removed: number }
export interface Tok { input: number; output: number; cache_read: number; cache_write: number }
export interface Lines { added: number; removed: number }
export interface CodeStats {
  lines: Lines; edits: number; edit_errors: number; files_created: number
  by_ext: Record<string, Lines>; days: Record<string, Lines>; file_edits: Record<string, number>
  commands: number; command_errors: number; tests: number; test_errors: number; builds: number; build_errors: number
  commits: number; pushes: number; prs: number; reads: number
}
export interface CcSession {
  id: string; path: string; project: string; project_dir: string; size: number; subagents: number; bot?: string | null
  cwd?: string; first_ts?: string; last_ts?: string; first_prompt?: string; title?: string; branch?: string; version?: string
  cost_usd?: number; user_msgs: number; assistant_msgs: number; tokens: Tok; by_model: Record<string, Tok>
  tools: Record<string, number>; files: string[]; archived?: 'yes' | 'stale'; days: Record<string, Record<string, Tok>>; hours: Record<string, number>
  code?: CodeStats
  /** 5-minute activity slots (minutes since epoch / 5) */
  active_slots?: number[]
  /** time Claude spent on prompts */
  busy_ms?: number
  /** Claude Code deleted the transcript: an archived copy (archived = 'yes') or metrics only */
  gone?: boolean
}
export interface FolderInfo { path: string; name: string; exists: boolean; claude_md: string[]; has_dot_claude: boolean; git_branch?: string | null }
export interface SearchHit { path: string; id: string; snippet: string; count: number }

export const api = {
  getState: () => invoke<AppState>('get_state'),
  envCheck: () => invoke<Check[]>('env_check'),
  claudeInstalls: () => invoke<ClaudeInstall[]>('claude_installs'),
  setClaudeBin: (path: string) => invoke<void>('set_claude_bin', { path }),
  voiceStatus: () => invoke<{ model_ready: boolean; downloading: boolean; downloaded: number; total: number; recording: boolean }>('voice_status'),
  voiceDownload: () => invoke<void>('voice_download'),
  voiceStart: () => invoke<void>('voice_start'),
  voiceStop: (cancel: boolean, hints?: string) => invoke<{ text: string; lang: string | null; blocked: boolean }>('voice_stop', { cancel, hints: hints ?? null }),
  openMicSettings: () => invoke<void>('open_mic_settings'),
  ttsStatus: () => invoke<TtsStatus>('tts_status'),
  ttsInstall: () => invoke<void>('tts_install'),
  ttsPrepare: (lang: string) => invoke<void>('tts_prepare', { lang }),
  /** a WAV file */
  ttsSpeak: (text: string, lang: string, voice?: string) => invoke<ArrayBuffer>('tts_speak', { text, lang, voice: voice ?? null }),
  ttsRemove: () => invoke<void>('tts_remove'),
  setSpokenBots: (bots: string[]) => invoke<void>('set_spoken_bots', { bots }),
  limitsState: () => invoke<[boolean, LimitHit[]]>('limits_state'),
  setAutoContinue: (on: boolean) => invoke<void>('set_auto_continue', { on }),
  claudeProfiles: () => invoke<ClaudeProfile[]>('claude_profiles'),
  setClaudeProfile: (dir: string) => invoke<void>('set_claude_profile', { dir }),
  setVault: (path: string, starters: string[]) => invoke<void>('set_vault', { path, starters }),
  setNtfy: (topic: string | null) => invoke<void>('set_ntfy', { topic }),
  testNotification: () => invoke<void>('test_notification'),

  listBots: () => invoke<Bot[]>('list_bots'),
  saveBot: (id: string, profile: BotProfile, description: string, claudeMd?: string) => invoke<Bot>('save_bot', { id, profile, description, claudeMd }),
  deleteBot: (id: string) => invoke<string>('delete_bot', { id }),
  createBot: (profile: BotProfile, description: string, claudeMd: string) => invoke<Bot>('create_bot', { profile, description, claudeMd }),

  fsList: (dir: string) => invoke<FsEntry[]>('fs_list', { dir }),
  fsRead: (path: string) => invoke<FileView>('fs_read', { path }),
  /** Open a file with its default app (vault and bot folders only; programs and scripts are refused). */
  openPath: (path: string) => invoke<void>('open_path', { path }),
  /** Open a file in an app; no `app` shows the OS app picker. Returns the app picked (macOS), null if cancelled. */
  openWith: (path: string, project?: string, app?: string) => invoke<string | null>('open_with', { path, project, app }),
  listEditors: () => invoke<{ name: string; path: string; icon: string | null }[]>('list_editors'),
  focusChromeTab: (tabId: number | null, url: string | null) => invoke<void>('focus_chrome_tab', { tabId, url }),
  usageState: () => invoke<Usage>('usage_state'),
  usageProbe: () => invoke<string>('usage_probe'),
  usageSetLimits: (limits: Limits) => invoke<void>('usage_set_limits', { limits }),
  folderInfo: (path: string) => invoke<FolderInfo>('folder_info', { path }),
  contextWindow: (bot: string, force = false) => invoke<ContextWindow>('context_window', { bot, force }),
  listTeams: () => invoke<Team[]>('list_teams'),
  createTeam: (name: string) => invoke<Team>('create_team', { name }),
  saveTeam: (id: string, name: string, order: number) => invoke<Team>('save_team', { id, name, order }),
  deleteTeam: (id: string) => invoke<void>('delete_team', { id }),
  botSessions: (id: string) => invoke<BotSessions>('bot_sessions', { id }),
  startBot: (id: string, opts?: { fresh?: boolean; prompt?: string; session?: string; cols?: number; rows?: number }) => invoke<SessionInfo>('start_bot', { id, opts }),
  startResume: (sessionId: string, cwd: string) => invoke<SessionInfo>('start_resume', { sessionId, cwd }),
  stopSession: (id: string) => invoke<void>('stop_session', { id }),
  killSession: (id: string) => invoke<void>('kill_session', { id }),
  writePty: (id: string, data: string) => invoke<void>('write_pty', { id, data }),
  resizePty: (id: string, cols: number, rows: number) => invoke<void>('resize_pty', { id, cols, rows }),
  ptySnapshot: (id: string) => invoke<string>('pty_snapshot', { id }),
  sendPrompt: (id: string, text: string) => invoke<void>('send_prompt', { id, text }),
  readTranscript: (bot: string) => invoke<{ session_id: string | null; path: string | null; lines: string[] }>('read_transcript', { bot }),

  vaultTree: () => invoke<Entry[]>('vault_tree'),
  readFile: (path: string) => invoke<string>('read_file', { path }),
  writeFile: (path: string, content: string) => invoke<void>('write_file', { path, content }),
  vaultAbs: (path: string) => invoke<string>('vault_abs', { path }),
  importFiles: (paths: string[]) => invoke<string[]>('import_files', { paths }),
  listReports: (bot?: string) => invoke<Report[]>('list_reports', { bot }),

  listSchedules: () => invoke<Schedule[]>('list_schedules'),
  createSchedule: (bot: string, title: string, cron: string, kind: string, prompt: string) => invoke<string>('create_schedule', { bot, title, cron, kind, prompt }),
  schedulePrompt: (bot: string, title: string, prompt: string) => invoke<string>('schedule_prompt', { bot, title, prompt }),

  gitStatus: (cwd: string) => invoke<GitStatus>('git_status', { cwd }),
  gitDiff: (root: string, file: string, untracked: boolean) => invoke<string>('git_diff', { root, file, untracked }),
  /** Who changed each uncommitted file: a GhostTeam bot, another Claude Code session, or by hand. */
  gitAttribution: (root: string, files: string[]) => invoke<Record<string, Actor[]>>('git_attribution', { root, files }),
  gitAction: (root: string, action: string, file?: string, message?: string) => invoke<string>('git_action', { root, action, file, message }),

  answerPrompt: (id: string, decision: Decision) => invoke<void>('answer_prompt', { id, decision }),
  resolveApproval: (id: string, approve: boolean, body?: string) => invoke<void>('resolve_approval', { id, approve, body }),
  postNote: (text: string) => invoke<void>('post_note', { text }),

  ccIndex: (profile?: string | null) => invoke<{ sessions: CcSession[]; cleanup_days: number; took_ms: number }>('cc_index', { profile: profile ?? null }),
  ccSearch: (query: string, profile?: string | null) => invoke<SearchHit[]>('cc_search', { query, profile: profile ?? null }),
  ccRead: (path: string) => invoke<string[]>('cc_read', { path }),
  ccExport: (path: string, title: string) => invoke<string>('cc_export', { path, title }),
  ccArchive: (path: string) => invoke<string>('cc_archive', { path }),
}

export interface Actor {
  kind: 'bot' | 'claude' | 'manual'
  bot?: string | null
  session?: string | null
  cwd?: string | null
  edits: number
  last: number
  /** only seen in a shell command (sed, a script…), not an edit tool */
  shell: boolean
}

export interface TtsStatus { available: boolean; installed: boolean; installing: boolean; models: string[]; running: string[]; disk_bytes: number }
