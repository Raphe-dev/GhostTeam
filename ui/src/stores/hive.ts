import { defineStore } from 'pinia'
import { markRaw, reactive, ref, computed, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Terminal } from '@xterm/xterm'
import { parseUsageScreen } from '@/lib/usageScreen'
import { api, type Approval, type ContextWindow, type Team, type Bot, type BotStatus, type FeedItem, type Prompt, type Report, type SessionInfo , type Usage, type LimitHit } from '@/lib/api'
import { Transcript } from '@/lib/transcript'
import { ensureTerminal, writeTerminal, retheme } from './terminals'

export interface HookEvent { bot: string; event: string; tool?: string; input?: any; response?: any; message?: string; ts: number }

export const useHive = defineStore('hive', () => {
  const ready = ref(false)
  const vault = ref<string | null>(null)
  const claudeBin = ref<string | null>(null)
  const ntfyTopic = ref<string | null>(null)
  const platform = ref('macos')
  const bots = ref<Bot[]>([])
  const teams = ref<Team[]>([])
  const statuses = reactive<Record<string, BotStatus>>({})
  const sessions = reactive<Record<string, SessionInfo>>({})
  const approvals = ref<Approval[]>([])
  const feed = ref<FeedItem[]>([])
  const reports = ref<Report[]>([])
  const hookEvents = reactive<Record<string, HookEvent[]>>({})
  const transcripts = new Map<string, Transcript>()
  const transcriptTick = reactive<Record<string, number>>({})
  const vaultTick = ref(0)
  const theme = ref<'dark' | 'light'>((localStorage.getItem('hive.theme') as any) ?? 'dark')
  const paletteOpen = ref(false)
  // asks the sidebar to open the new-bot editor / the new-team field (e.g. from the Orchestrator's intro)
  const newBotTick = ref(0)
  const newTeamTick = ref(0)
  // permission requests / questions waiting for an answer in the chat
  const prompts = reactive<Record<string, Prompt[]>>({})
  // plan limits + live session stats, from Claude Code's status line
  const usage = ref<Usage>({ limits: null, sessions: {} })
  const checkingUsage = ref(false)
  /** Runs Claude Code's /usage in a hidden, throwaway session and reads the limits off its screen. */
  async function checkUsage() {
    if (checkingUsage.value) return
    checkingUsage.value = true
    try {
      const raw = await api.usageProbe()
      const term = new Terminal({ cols: 100, rows: 60, allowProposedApi: true })
      await new Promise<void>(r => term.write(raw, () => r()))
      const b = term.buffer.active
      const lines: string[] = []
      for (let i = 0; i < b.length; i++) lines.push(b.getLine(i)?.translateToString(true) ?? '')
      term.dispose()
      const limits = parseUsageScreen(lines)
      if (!limits) throw new Error("Couldn't read the limits from Claude Code's /usage screen.")
      await api.usageSetLimits(limits)
      usage.value = { ...usage.value, limits: { ...limits, from: 'check' } }
    } finally { checkingUsage.value = false }
  }
  function addPrompt(p: Prompt) { const l = (prompts[p.bot] ??= []); if (!l.some(x => x.id === p.id)) l.push(p) }
  function dropPrompt(id: string, bot: string) { if (prompts[bot]) prompts[bot] = prompts[bot].filter(p => p.id !== id) }
  // ── unread answers ──
  // A bot's new reply counts as unread unless you're looking at that bot (window focused).
  // Kept across restarts; cleared when you open the bot.
  const unread = reactive<Record<string, { n: number; preview: string; ts: number }>>(JSON.parse(localStorage.getItem('hive.unread') ?? '{}'))
  const viewing = ref<string | null>(null)
  const focused = ref(typeof document === 'undefined' ? true : document.hasFocus())
  const saveUnread = () => localStorage.setItem('hive.unread', JSON.stringify(unread))
  function markRead(id: string) { if (unread[id]) { delete unread[id]; saveUnread() } }
  function setViewing(id: string | null) { viewing.value = id; if (id && focused.value) markRead(id) }
  function noteReplies(id: string, before: number, t: Transcript) {
    const texts = t.items.filter(i => i.kind === 'text')
    const added = texts.length - before
    if (added <= 0 || (viewing.value === id && focused.value)) return
    const last = texts[texts.length - 1] as Extract<typeof texts[number], { kind: 'text' }>
    const preview = last.text.replace(/[#*`>_\[\]]/g, '').replace(/\s+/g, ' ').trim().slice(0, 120)
    unread[id] = { n: (unread[id]?.n ?? 0) + added, preview, ts: Date.now() }
    saveUnread()
  }
  const unreadTotal = computed(() => Object.values(unread).reduce((a, u) => a + u.n, 0))
  // messages you sent that the transcript hasn't shown yet
  const outbox = reactive<Record<string, { text: string; ts: number }[]>>({})
  // bots that just finished a turn do a little celebration
  const celebrating = reactive<Record<string, boolean>>({})
  function celebrate(id: string) {
    celebrating[id] = true
    setTimeout(() => { celebrating[id] = false }, 3600)
  }

  function applyTheme() {
    document.documentElement.classList.toggle('dark', theme.value === 'dark')
    localStorage.setItem('hive.theme', theme.value)
    retheme()
  }
  function toggleTheme() { theme.value = theme.value === 'dark' ? 'light' : 'dark'; applyTheme() }

  const botById = (id: string) => bots.value.find(b => b.id === id)
  const statusOf = (id: string) => statuses[id]?.status ?? (sessions[id]?.alive ? 'idle' : 'stopped')
  /** What to show for a bot: the Orchestrator is always around, so it reads "idle" rather than offline when its session isn't running. */
  const shownStatus = (id: string) => {
    const s = statusOf(id)
    return s === 'stopped' && botById(id)?.profile.orchestrator ? 'idle' : s
  }
  const pendingApprovals = computed(() => approvals.value.filter(a => a.status === 'pending'))
  const working = computed(() => bots.value.filter(b => statusOf(b.id) === 'working'))
  const needsYou = computed(() => bots.value.filter(b => statusOf(b.id) === 'needs_you'))
  const anyWorking = computed(() => working.value.length > 0)
  const orchestrator = computed(() => bots.value.find(b => b.profile.orchestrator))

  function transcript(id: string): Transcript {
    let t = transcripts.get(id)
    if (!t) { t = markRaw(new Transcript()); transcripts.set(id, t) }
    return t
  }
  function bump(id: string) { transcriptTick[id] = (transcriptTick[id] ?? 0) + 1 }

  async function loadTranscript(bot: string) {
    const r = await api.readTranscript(bot)
    const t = transcript(bot)
    if (r.session_id && (t as any).sid && (t as any).sid !== r.session_id) {
      transcripts.delete(bot)
      return loadTranscript(bot)
    }
    ;(t as any).sid = r.session_id
    if (t.add(r.lines)) bump(bot)
  }

  async function refreshBots() {
    if (!vault.value) return
    const [b, t] = await Promise.all([api.listBots(), api.listTeams().catch(() => [] as Team[])])
    bots.value = b
    teams.value = t
  }
  // ── teams: groups of bots with a shared Teams/<id>/MEMORY.md ──
  const teamOf = (botId: string) => { const t = botById(botId)?.profile.team; return t ? teams.value.find(x => x.id === t) : undefined }
  async function createTeam(name: string) { const t = await api.createTeam(name); teams.value = [...teams.value, t]; return t }
  async function renameTeam(id: string, name: string) {
    const t = teams.value.find(x => x.id === id)
    if (!t) return
    const saved = await api.saveTeam(id, name, t.order)
    teams.value = teams.value.map(x => (x.id === id ? saved : x))
  }
  /** Takes the bots out of the team first, then removes it. Its MEMORY.md stays in Teams/<id>/. */
  async function deleteTeam(id: string) {
    for (const b of bots.value.filter(x => x.profile.team === id)) await saveProfile(b.id, { team: null })
    await api.deleteTeam(id)
    teams.value = teams.value.filter(x => x.id !== id)
  }
  async function setBotTeam(botId: string, team: string | null) { await saveProfile(botId, { team }) }
  async function refreshReports() {
    if (!vault.value) return
    reports.value = await api.listReports()
  }

  async function init() {
    const s = await api.getState()
    vault.value = s.vault
    claudeBin.value = s.claude_bin
    ntfyTopic.value = s.ntfy_topic
    platform.value = s.platform
    for (const st of s.statuses) statuses[st.bot] = st
    for (const se of s.sessions) {
      sessions[se.id] = se
      if (se.alive) ensureTerminal(se.id, true)
    }
    approvals.value = s.approvals
    feed.value = s.feed
    for (const p of s.prompts ?? []) addPrompt(p)
    applyTheme()

    await listen<{ id: string; data: string }>('pty-output', e => writeTerminal(e.payload.id, e.payload.data))
    await listen<SessionInfo>('session', e => {
      const prev = sessions[e.payload.id]
      if (prev && prev.session_id !== e.payload.session_id) { transcripts.delete(e.payload.id); bump(e.payload.id) }
      sessions[e.payload.id] = e.payload
    })
    await listen<BotStatus>('bot-status', e => {
      const prev = statuses[e.payload.bot]?.status
      if (prev === 'working' && e.payload.status === 'idle') celebrate(e.payload.bot)
      if (e.payload.status === 'idle') flushPending(e.payload.bot)
      statuses[e.payload.bot] = e.payload
    })
    await listen<{ id: string; session_id: string; lines: string[] }>('transcript', e => {
      const t = transcript(e.payload.id)
      if ((t as any).sid && (t as any).sid !== e.payload.session_id) {
        transcripts.delete(e.payload.id)
        return void loadTranscript(e.payload.id)
      }
      ;(t as any).sid = e.payload.session_id
      const before = t.items.filter(i => i.kind === 'text').length
      if (t.add(e.payload.lines)) { bump(e.payload.id); noteReplies(e.payload.id, before, t) }
    })
    window.addEventListener('focus', () => { focused.value = true; if (viewing.value) markRead(viewing.value) })
    window.addEventListener('blur', () => (focused.value = false))
    // dock badge: unread replies + bots waiting on you
    watch(() => unreadTotal.value + needsYou.value.length, n => { getCurrentWindow().setBadgeCount(n || undefined).catch(() => {}) }, { immediate: true })
    await listen<FeedItem>('feed', e => { feed.value = [...feed.value.slice(-500), e.payload] })
    await listen<Approval>('approval', e => {
      const i = approvals.value.findIndex(a => a.id === e.payload.id)
      if (i >= 0) approvals.value.splice(i, 1, e.payload)
      else approvals.value.push(e.payload)
    })
    await listen<Prompt>('prompt', e => addPrompt(e.payload))
    await listen<Usage>('usage', e => (usage.value = e.payload))
    await listen<LimitHit & { cleared?: boolean }>('limit', e => {
      if (e.payload.cleared) delete limits[e.payload.bot]
      else limits[e.payload.bot] = e.payload
    })
    api.limitsState().then(([on, hits]) => { autoContinue.value = on; for (const h of hits) limits[h.bot] = h }).catch(() => {})
    api.usageState().then(u => (usage.value = u)).catch(() => {})
    await listen<{ id: string; bot: string }>('prompt-done', e => dropPrompt(e.payload.id, e.payload.bot))
    await listen('bots-changed', () => refreshBots())
    await listen('vault-changed', () => { vaultTick.value++; refreshReports(); api.listTeams().then(t => (teams.value = t)).catch(() => {}) })
    await listen<HookEvent>('hook-event', e => {
      const list = (hookEvents[e.payload.bot] ??= [])
      list.push(e.payload)
      if (list.length > 300) list.splice(0, list.length - 300)
    })

    if (vault.value) await Promise.all([refreshBots(), refreshReports()])
    ready.value = true
  }

  async function openVault(path: string, starters: string[]) {
    await api.setVault(path, starters)
    vault.value = path
    const s = await api.getState()
    approvals.value = s.approvals
    feed.value = s.feed
    await Promise.all([refreshBots(), refreshReports()])
  }

  async function start(id: string, opts?: { fresh?: boolean; prompt?: string; session?: string }) {
    // a different conversation: drop the old chat and any message still marked as sent to it
    if (opts?.fresh || opts?.session) { transcripts.delete(id); delete outbox[id]; bump(id) }
    ensureTerminal(id)
    const info = await api.startBot(id, opts)
    sessions[id] = info
    return info
  }

  // ── model / effort / working folder ──
  // Saved to Bot.md so the next session uses it; a live session is switched with Claude Code's own
  // /model and /effort commands (sent when the bot is idle, since they come from a user click).
  const pending = reactive<Record<string, Record<string, string>>>({})
  async function saveProfile(id: string, patch: Partial<Bot['profile']>) {
    const b = botById(id)
    if (!b) return
    const saved = await api.saveBot(id, JSON.parse(JSON.stringify({ ...b.profile, ...patch })), b.description)
    const i = bots.value.findIndex(x => x.id === id)
    if (i >= 0) bots.value.splice(i, 1, saved)
    return saved
  }
  async function setOption(id: string, key: 'model' | 'effort', value: string) {
    await saveProfile(id, { [key]: value })
    if (!sessions[id]?.alive) return
    if (key === 'effort' && value === 'default') return // no live equivalent; applies next session
    const cmd = `/${key} ${value}`
    if (statusOf(id) === 'idle') await api.sendPrompt(id, cmd)
    else (pending[id] ??= {})[key] = cmd
  }
  function flushPending(id: string) {
    const p = pending[id]
    if (!p) return
    delete pending[id]
    const cmds = Object.values(p)
    cmds.forEach((c, i) => setTimeout(() => api.sendPrompt(id, c).catch(() => {}), 400 + i * 900))
  }
  /** Points the bot at another folder. A live session is restarted there (the old one stays in history). */
  async function setFolder(id: string, cwd: string | null, restart: boolean) {
    await saveProfile(id, { cwd })
    if (restart && sessions[id]?.alive) {
      await api.stopSession(id)
      for (let i = 0; i < 40 && sessions[id]?.alive; i++) await new Promise(r => setTimeout(r, 100))
      await start(id)
    }
  }

  // ── sessions: save & start fresh, compact, switch (Sessions panel) ──
  // Every step here comes from a click in the panel; GhostTeam never messages a bot on its own.
  type FreshStep = 'resuming' | 'saving' | 'restarting' | 'done' | 'error'
  const freshFlow = reactive<Record<string, { step: FreshStep; error?: string; at: number }>>({})
  const sleep = (ms: number) => new Promise(r => setTimeout(r, ms))
  async function until(cond: () => boolean, ms: number) {
    const t0 = Date.now()
    while (!cond()) { if (Date.now() - t0 > ms) return false; await sleep(250) }
    return true
  }
  /** Stops the live session (it stays resumable) and starts again with `opts`. */
  async function restart(id: string, opts: { fresh?: boolean; session?: string }) {
    if (sessions[id]?.alive) {
      await api.stopSession(id)
      if (!(await until(() => !sessions[id]?.alive, 10000))) throw new Error('The current session didn’t stop.')
    }
    return start(id, opts)
  }
  function handoffPrompt(b: Bot) {
    const d = new Date(), p = (n: number) => String(n).padStart(2, '0')
    const stamp = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}`
    return `GhostTeam is about to clear this conversation and start you a fresh session. Before that, save what matters:
1. Update ${b.dir}/MEMORY.md with anything durable from this session: decisions, conventions, the user's preferences, gotchas. Keep it short; put detail in ${b.dir}/Notes/.
${teamOf(b.id) ? `   Anything every ${teamOf(b.id)!.name} teammate should know goes in the team memory, ${teamOf(b.id)!.dir}/MEMORY.md.
` : ''}2. Write a handoff note to ${b.dir}/Journal/${stamp}-handoff.md: what you were working on, where it stands, open questions, next steps, and the key files. Your next session will read it.
Don't start new work. When both are saved, reply with one short line.`
  }
  async function saveAndStartFresh(id: string) {
    const b = botById(id)
    if (!b) return
    freshFlow[id] = { step: 'resuming', at: Date.now() }
    const set = (step: FreshStep, error?: string) => { freshFlow[id] = { ...freshFlow[id], step, error } }
    try {
      if (!sessions[id]?.alive) {
        await start(id)
        statuses[id] = { ...(statuses[id] ?? { bot: id }), status: 'starting', since: Date.now(), detail: null, tool: null } as BotStatus
        if (!(await until(() => statusOf(id) === 'idle', 60000))) throw new Error('The session didn’t start in time. Nothing was changed.')
      } else if (statusOf(id) !== 'idle') {
        throw new Error('The bot is busy. Try again when it has finished.')
      }
      set('saving')
      await send(id, handoffPrompt(b))
      // the turn ends with the Stop hook (idle); permission prompts on the way are yours to answer
      if (!(await until(() => statusOf(id) === 'idle' || !sessions[id]?.alive, 20 * 60e3))) throw new Error('Saving took too long. The session is untouched: check the chat, then try again.')
      if (!sessions[id]?.alive) throw new Error('The session ended before saving finished. Nothing was cleared.')
      set('restarting')
      await restart(id, { fresh: true })
      set('done')
    } catch (e: any) {
      set('error', String(e?.message ?? e))
    }
  }
  // the real auto-compact window for each bot (its model + folder), read with Claude Code's /context
  const ctxWindows = reactive<Record<string, { w?: ContextWindow; checking?: boolean; error?: string }>>({})
  async function checkWindow(id: string, force = false) {
    const cur = (ctxWindows[id] ??= {})
    if (cur.checking || (cur.w && !force)) return
    ctxWindows[id] = { ...cur, checking: true, error: undefined }
    try { ctxWindows[id] = { w: await api.contextWindow(id, force) } }
    catch (e: any) { ctxWindows[id] = { ...ctxWindows[id], checking: false, error: String(e?.message ?? e) } }
  }
  /** Tokens before Claude Code compacts: the checked value, else what the live status line reports. */
  function windowFor(id: string): number | null {
    return ctxWindows[id]?.w?.window ?? usage.value.sessions[id]?.context_size ?? null
  }
  async function startFresh(id: string) { await restart(id, { fresh: true }) }
  async function switchSession(id: string, session: string) { await restart(id, { session }) }
  async function compactSession(id: string) { if (sessions[id]?.alive && statusOf(id) === 'idle') await send(id, '/compact') }

  // ── Stop that always gets through ──
  // Claude Code normally stops on Esc, but not always (e.g. while its request is stalled at a usage limit):
  // try again, then Ctrl-C, then offer to end the session (the conversation is kept and resumes on the next message).
  // ── usage limits: the bot stops at the limit, and carries on when it resets (unless turned off) ──
  const limits = reactive<Record<string, LimitHit>>({})
  const autoContinue = ref(true)
  async function setAutoContinue(on: boolean) {
    autoContinue.value = on
    await api.setAutoContinue(on).catch(() => {})
  }

  const stuck = reactive<Record<string, boolean>>({})
  const stopping = reactive<Record<string, boolean>>({})
  async function interrupt(id: string) {
    if (stopping[id]) return
    stopping[id] = true
    stuck[id] = false
    const key = (d: string) => api.writePty(id, d).catch(() => {})
    const still = () => statusOf(id) === 'working' && !!sessions[id]?.alive
    try {
      await key('\x1b')
      for (const [wait, k] of [[1500, '\x1b'], [2500, '\x03']] as const) {
        await new Promise(r => setTimeout(r, wait))
        if (!still()) return
        await key(k)
      }
      await new Promise(r => setTimeout(r, 4000))
      if (still()) stuck[id] = true
    } finally { stopping[id] = false }
  }
  /** Ends the session process: the last resort when it won't stop. */
  async function forceStop(id: string) {
    stuck[id] = false
    await api.killSession(id).catch(() => {})
    statuses[id] = { ...(statuses[id] ?? { bot: id, since: Date.now() }), status: 'stopped', since: Date.now(), detail: null, tool: null } as BotStatus
  }

  async function send(id: string, text: string) {
    if (!text.startsWith('/')) (outbox[id] ??= []).push({ text, ts: Date.now() })
    if (!sessions[id]?.alive) await start(id, { prompt: text })
    else await api.sendPrompt(id, text)
    statuses[id] = { ...(statuses[id] ?? { bot: id, since: Date.now() }), status: 'working', since: Date.now(), detail: null, tool: null } as BotStatus
  }

  return {
    stuck, stopping, interrupt, forceStop, limits, autoContinue, setAutoContinue,
    ready, vault, claudeBin, ntfyTopic, platform, bots, statuses, sessions, approvals, feed, reports, hookEvents,
    transcriptTick, vaultTick, theme, paletteOpen, newBotTick, newTeamTick, celebrating, celebrate,
    teams, teamOf, createTeam, renameTeam, deleteTeam, setBotTeam,
    ctxWindows, checkWindow, windowFor,
    freshFlow, saveAndStartFresh, startFresh, switchSession, compactSession,
    botById, statusOf, shownStatus, pendingApprovals, working, needsYou, anyWorking, orchestrator,
    transcript, loadTranscript, refreshBots, refreshReports, init, openVault, start, send, toggleTheme, unread, unreadTotal, markRead, setViewing, prompts, dropPrompt, usage, checkingUsage, checkUsage, outbox, saveProfile, setOption, setFolder, pending,
  }
})
