<script setup lang="ts">
import { computed, markRaw, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { api, type CcSession, type ClaudeProfile, type SearchHit } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { Transcript } from '@/lib/transcript'
import StatTile from '@/components/StatTile.vue'
import AreaChart from '@/components/AreaChart.vue'
import LinesChart from '@/components/LinesChart.vue'
import BarList from '@/components/BarList.vue'
import Heatmap from '@/components/Heatmap.vue'
import ChatView from '@/components/ChatView.vue'
import TerminalPane from '@/components/TerminalPane.vue'
import ThinkingOrb from '@/components/ThinkingOrb.vue'
import UsagePanel from '@/components/UsagePanel.vue'
import { ago, compact, modelShort, projectName, usd } from '@/lib/format'
import { langColor, langName } from '@/lib/languages'
import { baseName } from '@/lib/files'

const hive = useHive()
const route = useRoute()
const sessions = ref<CcSession[]>([])
const cleanupDays = ref(30)
const tookMs = ref(0)
const loading = ref(true)
const period = ref<7 | 30 | 90 | 0>(30)
const tabView = ref<'history' | 'usage'>((localStorage.getItem('hive.managerView') as any) === 'usage' ? 'usage' : 'history')
watch(tabView, v => localStorage.setItem('hive.managerView', v))
const project = ref<string | null>(null)
const q = ref(String(route.query.q ?? ''))
const hits = ref<SearchHit[] | null>(null)
const searching = ref(false)
const viewing = ref<CcSession | null>(null)
const viewer = ref<Transcript | null>(null)
const viewerTick = ref(0)
const resumed = ref<string | null>(null)
const toast = ref('')

// another Claude Code profile, just for a look: reset to the app's own whenever you come back here
const profiles = ref<ClaudeProfile[]>([])
const viewProfile = ref<string | null>(null)
const otherProfile = computed(() => !!viewProfile.value && !profiles.value.find(p => p.dir === viewProfile.value)?.active)
api.claudeProfiles().then(p => (profiles.value = p)).catch(() => {})
watch(viewProfile, () => { project.value = null; viewing.value = null; hits.value = null; sessions.value = []; load(); if (q.value) fullSearch() })

async function load() {
  loading.value = true
  const r = await api.ccIndex(viewProfile.value).catch(() => null)
  if (r) { sessions.value = r.sessions; cleanupDays.value = r.cleanup_days; tookMs.value = r.took_ms }
  loading.value = false
}
onMounted(() => { load(); if (q.value) fullSearch() })

const ms = (s?: string) => (s ? Date.parse(s) : 0)
const inPeriod = computed(() => {
  const cutoff = period.value ? Date.now() - period.value * 86400e3 : 0
  return sessions.value.filter(s => ms(s.last_ts) >= cutoff && (!project.value || s.project === project.value))
})
const totalTok = (t: { input: number; output: number; cache_read: number; cache_write: number }) => t.input + t.output + t.cache_write + t.cache_read
const stats = computed(() => {
  const ss = inPeriod.value
  const days = new Set<string>()
  let input = 0, output = 0, cacheR = 0, cacheW = 0, cost = 0, busy = 0
  // working time: 5-minute slots with activity, merged across sessions so parallel bots don't add up
  const slots = new Set<number>()
  const slotCutoff = period.value ? (Date.now() - period.value * 86400e3) / 300e3 : 0
  const models: Record<string, number> = {}
  for (const s of ss) {
    Object.keys(s.days).forEach(d => days.add(d))
    input += s.tokens.input; output += s.tokens.output; cacheR += s.tokens.cache_read; cacheW += s.tokens.cache_write
    cost += s.cost_usd ?? 0
    busy += s.busy_ms ?? 0
    for (const x of s.active_slots ?? []) if (x >= slotCutoff) slots.add(x)
    for (const [m, t] of Object.entries(s.by_model)) models[m] = (models[m] ?? 0) + totalTok(t)
  }
  const top = Object.entries(models).sort((a, b) => b[1] - a[1])[0]?.[0]
  const work = slots.size * 300e3
  const workDays = new Set([...slots].map(x => new Date(x * 300e3).toDateString())).size
  return { n: ss.length, days: days.size, input, output, cacheR, cacheW, cost, top, work, workDays, busy }
})

// 12h 20m → "12h", 3h 40m → "3h 40m", 25m → "25m"
const fmtHours = (msv: number) => {
  const m = Math.round(msv / 60e3)
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  return h >= 10 ? `${h}h` : `${h}h${m % 60 ? ` ${m % 60}m` : ''}`
}
const workTitle = 'Time with activity in any session, in 5-minute steps; a pause of over 10 minutes counts as a break. Sessions running at the same time count once. Per day is averaged over days with activity. Claude busy is the time Claude spent working on your prompts, added up across sessions, so with bots in parallel it can exceed working time.'
const MODEL_COLORS = ['#c678dd', '#61afef', '#98c379', '#e06c75', '#e5c07b', '#56b6c2']
const chart = computed(() => {
  const n = period.value || 90
  const labels: string[] = []
  for (let i = n - 1; i >= 0; i--) {
    const d = new Date(Date.now() - i * 86400e3)
    labels.push(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`)
  }
  const per: Record<string, Record<string, number>> = {}
  for (const s of inPeriod.value) for (const [d, ms_] of Object.entries(s.days)) for (const [m, t] of Object.entries(ms_)) {
    const k = modelShort(m) || m
    ;(per[k] ??= {})[d] = (per[k][d] ?? 0) + t.input + t.output + t.cache_write
  }
  const series = Object.entries(per)
    .map(([name, byDay]) => ({ name, values: labels.map(l => byDay[l] ?? 0) }))
    .sort((a, b) => b.values.reduce((x, y) => x + y, 0) - a.values.reduce((x, y) => x + y, 0))
    .slice(0, 6)
    .map((s, i) => ({ ...s, color: MODEL_COLORS[i] }))
  return { labels, series }
})
const heat = computed(() => {
  const m: Record<string, number> = {}
  for (const s of sessions.value) if (s.first_ts) { const d = new Date(s.first_ts); const k = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; m[k] = (m[k] ?? 0) + 1 }
  return m
})
const projects = computed(() => {
  const m: Record<string, { n: number; tok: number }> = {}
  const cutoff = period.value ? Date.now() - period.value * 86400e3 : 0
  for (const s of sessions.value) if (ms(s.last_ts) >= cutoff) { const e = (m[s.project] ??= { n: 0, tok: 0 }); e.n++; e.tok += s.tokens.input + s.tokens.output + s.tokens.cache_write }
  return Object.entries(m).sort((a, b) => b[1].tok - a[1].tok).slice(0, 8).map(([p, v]) => ({ label: p, value: v.tok, sub: `${v.n} sessions` }))
})
const tools = computed(() => {
  const m: Record<string, number> = {}
  for (const s of inPeriod.value) for (const [k, n] of Object.entries(s.tools)) m[k] = (m[k] ?? 0) + n
  return Object.entries(m).sort((a, b) => b[1] - a[1]).slice(0, 10).map(([label, value]) => ({ label: label.startsWith('mcp__') ? label.split('__').slice(1).join(' · ') : label, value }))
})
const hours = computed(() => {
  const h = new Array(24).fill(0)
  for (const s of inPeriod.value) for (const [k, n] of Object.entries(s.hours)) h[+k] += n
  return h
})
// coding: exact line counts from Claude Code's own patches, outcomes from its Bash calls
const code = computed(() => {
  const c = { added: 0, removed: 0, edits: 0, editErrors: 0, created: 0, commands: 0, commandErrors: 0, tests: 0, testErrors: 0, builds: 0, buildErrors: 0, commits: 0, pushes: 0, prs: 0, reads: 0, sessionsWithEdits: 0 }
  const ext: Record<string, number> = {}
  const files: Record<string, { n: number; project: string }> = {}
  const days: Record<string, { added: number; removed: number }> = {}
  for (const s of inPeriod.value) {
    const k = s.code
    if (!k) continue
    c.added += k.lines.added; c.removed += k.lines.removed; c.edits += k.edits; c.editErrors += k.edit_errors; c.created += k.files_created
    c.commands += k.commands; c.commandErrors += k.command_errors; c.tests += k.tests; c.testErrors += k.test_errors
    c.builds += k.builds; c.buildErrors += k.build_errors; c.commits += k.commits; c.pushes += k.pushes; c.prs += k.prs; c.reads += k.reads
    if (k.edits) c.sessionsWithEdits++
    for (const [e, l] of Object.entries(k.by_ext)) ext[e] = (ext[e] ?? 0) + l.added + l.removed
    for (const [f, n] of Object.entries(k.file_edits)) { const e = (files[f] ??= { n: 0, project: s.project }); e.n += n }
    for (const [d, l] of Object.entries(k.days)) { const e = (days[d] ??= { added: 0, removed: 0 }); e.added += l.added; e.removed += l.removed }
  }
  return { ...c, ext, files, days, fileCount: Object.keys(files).length }
})
const pctOk = (n: number, bad: number) => (n ? Math.round(((n - bad) / n) * 100) : 0)
const linesChart = computed(() => {
  const labels = chart.value.labels
  return { labels, added: labels.map(l => code.value.days[l]?.added ?? 0), removed: labels.map(l => code.value.days[l]?.removed ?? 0) }
})
const languages = computed(() => Object.entries(code.value.ext).sort((a, b) => b[1] - a[1]).slice(0, 6)
  .map(([e, n]) => ({ label: langName(e), value: n, color: langColor(e) })))
const hotFiles = computed(() => Object.entries(code.value.files).sort((a, b) => b[1].n - a[1].n).slice(0, 6)
  .map(([f, v]) => ({ label: baseName(f), value: v.n, sub: (f.startsWith(v.project) ? f.slice(v.project.length + 1) : f).split('/').slice(0, -1).join('/') || projectName(v.project) })))
const outcomes = computed(() => {
  const c = code.value
  const other = c.commands - c.tests - c.builds
  const other_err = c.commandErrors - c.testErrors - c.buildErrors
  return [
    { label: 'Test runs', value: c.tests, sub: c.tests ? `${pctOk(c.tests, c.testErrors)}% passed` : '', color: '#98c379' },
    { label: 'Builds & checks', value: c.builds, sub: c.builds ? `${pctOk(c.builds, c.buildErrors)}% passed` : '', color: '#61afef' },
    { label: 'Other commands', value: other, sub: other ? `${pctOk(other, other_err)}% succeeded` : '', color: '#7f848e' },
  ].filter(o => o.value > 0)
})
const git = computed(() => [
  { label: 'Commits', value: code.value.commits, color: '#c678dd' },
  { label: 'Pushes', value: code.value.pushes, color: '#c678dd' },
  { label: 'Pull requests opened', value: code.value.prs, color: '#c678dd' },
])
const hoursMax = computed(() => Math.max(1, ...hours.value))

const expiring = computed(() => sessions.value.filter(s => !s.gone && Date.now() - ms(s.last_ts) > (cleanupDays.value - 5) * 86400e3))
// sessions already copied to the vault archive are safe; only offer the rest
const atRisk = computed(() => expiring.value.filter(s => s.archived !== 'yes'))
const safeCount = computed(() => expiring.value.length - atRisk.value.length)
const archiving = ref(0)
const table = computed(() => {
  const t = q.value.toLowerCase().trim()
  let list = inPeriod.value
  if (hits.value) { const ids = new Map(hits.value.map(h => [h.id, h])); list = sessions.value.filter(s => ids.has(s.id)) }
  else if (t) list = list.filter(s => `${s.title} ${s.first_prompt} ${s.project} ${s.branch}`.toLowerCase().includes(t))
  return list.slice(0, 300)
})
const hitFor = (id: string) => hits.value?.find(h => h.id === id)

async function fullSearch() {
  if (q.value.trim().length < 2) { hits.value = null; return }
  searching.value = true
  hits.value = await api.ccSearch(q.value, viewProfile.value).catch(() => [])
  searching.value = false
}
watch(q, v => { if (!v.trim()) hits.value = null })

const goneCount = computed(() => inPeriod.value.filter(s => s.gone).length)
async function view(s: CcSession) {
  if (s.gone && s.archived !== 'yes') { flash('Claude Code deleted this conversation. GhostTeam kept its metrics only.'); return }
  viewing.value = s
  resumed.value = null
  const t = markRaw(new Transcript())
  t.add(await api.ccRead(s.path))
  viewer.value = t
  viewerTick.value++
}
async function resume(s: CcSession) {
  const info = await api.startResume(s.id, s.cwd ?? s.project)
  hive.sessions[info.id] = info
  resumed.value = info.id
}
async function exportIt(s: CcSession) {
  const rel = await api.ccExport(s.path, s.title || s.first_prompt || s.id)
  flash(`Exported to ${rel}`)
}
async function archive(list: CcSession[]) {
  let ok = 0
  const failed: string[] = []
  archiving.value = list.length
  for (const s of list) {
    try { await api.ccArchive(s.path); s.archived = 'yes'; ok++ } catch (e) { failed.push(String(e)) }
    archiving.value--
  }
  flash(failed.length ? `Archived ${ok}, ${failed.length} failed: ${failed[0]}` : `Archived ${ok} session${ok === 1 ? '' : 's'} (with sub-agent threads) to .ghostteam/archive`)
}
function flash(m: string) { toast.value = m; setTimeout(() => (toast.value = ''), 3000) }
const botOf = (s: CcSession) => (s.bot ? hive.botById(s.bot) : undefined)
</script>

<template>
  <div class="h-full overflow-y-auto relative">
    <div class="drag absolute inset-x-0 top-0 h-[52px] z-10" />
    <div class="max-w-[1320px] mx-auto px-8 pt-[60px] pb-12">
      <div class="flex items-end gap-4">
        <div>
          <div class="text-[22px] font-semibold tracking-tight">Claude Code Manager</div>
          <div class="text-muted text-[12.5px]">Every local Claude Code session on this machine · read-only · indexed in {{ tookMs }} ms</div>
        </div>
        <div class="no-drag relative z-20 flex p-0.5 rounded-lg border border-line bg-panel ml-4 mb-0.5">
          <button v-for="v in (['history', 'usage'] as const)" :key="v" class="px-3 py-1 rounded-md text-[12.5px]" :class="tabView === v ? 'bg-panel-2 text-fg shadow-sm' : 'text-muted'" @click="tabView = v">
            {{ v === 'history' ? 'History' : 'Usage' }}
          </button>
        </div>
        <div class="flex-1" />
        <template v-if="tabView === 'history'">
        <select v-if="profiles.length > 1" v-model="viewProfile" class="input !w-auto !py-1 !text-[12px]" title="Claude Code profile">
          <option v-for="p in profiles" :key="p.dir" :value="p.active ? null : p.dir">{{ p.name }}{{ p.active ? ' (GhostTeam)' : '' }}</option>
        </select>
        <div v-if="project" class="chip !py-1">📁 {{ projectName(project) }} <button class="ml-1" @click="project = null">✕</button></div>
        <div class="flex p-0.5 rounded-lg border border-line bg-panel">
          <button v-for="p in [7, 30, 90, 0] as const" :key="p" class="px-3 py-1 rounded-md text-[12px]" :class="period === p ? 'bg-panel-2 text-fg shadow-sm' : 'text-muted'" @click="period = p">{{ p ? `${p}d` : 'All' }}</button>
        </div>
        <button class="btn" @click="load">⟳</button>
        </template>
      </div>

      <UsagePanel v-if="tabView === 'usage'" class="mt-6" />

      <div v-else-if="loading && !sessions.length" class="py-24 grid place-items-center"><ThinkingOrb :size="44" /><div class="hv-shimmer mt-4">Indexing your Claude Code history…</div></div>
      <template v-else>
        <div v-if="otherProfile" class="mt-5 card px-4 py-2.5 flex items-center gap-3 text-[12.5px] text-muted">
          <span>👀</span> Viewing the <span class="font-medium text-fg">{{ profiles.find(p => p.dir === viewProfile)?.name }}</span> profile, read-only. Resume and archive work in GhostTeam's own profile.
          <button class="btn !py-0.5 ml-auto" @click="viewProfile = null">Back to mine</button>
        </div>
        <div v-else-if="atRisk.length" class="mt-5 card px-4 py-3 flex items-center gap-3 border-warn/40">
          <span class="text-xl">⏳</span>
          <div class="flex-1 text-[12.5px]">
            <span class="font-medium text-warn">{{ atRisk.length }} session{{ atRisk.length > 1 ? 's' : '' }}</span>
            {{ atRisk.some(s => s.archived === 'stale') ? 'not archived (or changed since archiving)' : 'not archived yet' }} will be auto-deleted by Claude Code soon (cleanupPeriodDays = {{ cleanupDays }}).
            <span v-if="safeCount" class="text-muted">{{ safeCount }} already archived.</span>
          </div>
          <button class="btn" :disabled="archiving > 0" @click="archive(atRisk)">{{ archiving ? `Archiving… ${archiving} left` : 'Archive copies now' }}</button>
        </div>
        <div v-else-if="safeCount && !otherProfile" class="mt-5 card px-4 py-2.5 flex items-center gap-3 text-[12.5px] text-muted">
          <span class="text-ok">✓</span> All {{ safeCount }} sessions near Claude Code's {{ cleanupDays }}-day cleanup are archived in <span class="font-mono">.ghostteam/archive</span>.
        </div>
        <div v-if="goneCount" class="mt-3 text-[11.5px] text-muted">
          Includes {{ goneCount }} session{{ goneCount === 1 ? '' : 's' }} Claude Code has deleted. GhostTeam keeps every session's metrics in <span class="font-mono">.ghostteam/history.json</span>, and the full conversation only when it was archived.
        </div>

        <div class="mt-5 grid grid-cols-5 gap-4">
          <StatTile icon="💬" label="Sessions" :value="stats.n" :sub="`${stats.days} active days`" />
          <StatTile icon="⏱" label="Working time" :value="fmtHours(stats.work)" :sub="`Claude busy ${fmtHours(stats.busy)}${stats.workDays ? ` · ${fmtHours(stats.work / stats.workDays)}/day` : ''}`" :title="workTitle" />
          <StatTile icon="⬆" label="Output tokens" :value="compact(stats.output)" :sub="`${compact(stats.input + stats.cacheW)} input + writes`" />
          <StatTile icon="♻" label="Cache reads" :value="compact(stats.cacheR)" sub="tokens served from cache" />
          <StatTile icon="💵" label="API-equivalent" :value="usd(stats.cost)" sub="estimate from Claude Code" />
        </div>

        <div class="mt-5 grid grid-cols-[1fr_360px] gap-5">
          <div class="card p-5">
            <div class="flex items-center mb-3"><div class="font-medium text-[13px]">Tokens by model</div><span class="ml-2 text-[11px] text-muted">input + output + cache writes</span></div>
            <AreaChart :labels="chart.labels" :series="chart.series" :height="230" />
          </div>
          <div class="card p-5">
            <div class="font-medium text-[13px] mb-3">Activity</div>
            <Heatmap :data="heat" :weeks="22" label="sessions" />
            <div class="mt-5 font-medium text-[13px] mb-2">Hour of day</div>
            <div class="flex items-end gap-[3px] h-16">
              <div v-for="(n, h) in hours" :key="h" class="flex-1 rounded-t-sm bg-gradient-to-t from-[#c678dd] to-[#61afef] transition-all duration-700" :style="{ height: Math.max(3, (n / hoursMax) * 100) + '%', opacity: n ? 1 : 0.2 }" :title="`${h}:00 · ${n} prompts`" />
            </div>
            <div class="flex justify-between text-[10px] text-muted mt-1"><span>0h</span><span>6h</span><span>12h</span><span>18h</span><span>23h</span></div>
          </div>
        </div>

        <!-- coding -->
        <div class="mt-8 flex items-baseline gap-2">
          <div class="text-[15px] font-semibold">Coding</div>
          <div class="text-[11.5px] text-muted">Exact lines from Claude Code's edits · tests and builds detected from the commands it ran</div>
        </div>
        <div v-if="!code.edits && !code.commands" class="mt-3 card p-5 text-[12.5px] text-muted">No edits or commands in this period.</div>
        <template v-else>
          <div class="mt-3 grid grid-cols-5 gap-4">
            <StatTile icon="±" label="Lines changed" :value="`+${compact(code.added)}`" :sub="`−${compact(code.removed)} removed · net ${code.added >= code.removed ? '+' : '−'}${compact(Math.abs(code.added - code.removed))}`" />
            <StatTile icon="📄" label="Files edited" :value="code.fileCount" :sub="`${code.created} created · ${code.edits} edits${code.editErrors ? ` · ${code.editErrors} retried` : ''}`" />
            <StatTile icon="✓" label="Tests" :value="code.tests" :sub="code.tests ? `${pctOk(code.tests, code.testErrors)}% passed · ${code.testErrors} failed` : 'no test runs found'" />
            <StatTile icon="🔨" label="Builds & checks" :value="code.builds" :sub="code.builds ? `${pctOk(code.builds, code.buildErrors)}% passed` : 'no builds found'" />
            <StatTile icon="⎇" label="Commits" :value="code.commits" :sub="`${code.pushes} push${code.pushes === 1 ? '' : 'es'} · ${code.prs} PR${code.prs === 1 ? '' : 's'}`" />
          </div>
          <div class="mt-5 grid grid-cols-[1fr_360px] gap-5">
            <div class="card p-5">
              <div class="flex items-center mb-3">
                <div class="font-medium text-[13px]">Lines per day</div>
                <span class="ml-2 text-[11px] text-muted">avg {{ code.sessionsWithEdits ? compact(Math.round((code.added + code.removed) / code.sessionsWithEdits)) : 0 }} lines per coding session · {{ code.edits ? (code.reads / code.edits).toFixed(1) : '0' }} reads/searches per edit</span>
              </div>
              <LinesChart :labels="linesChart.labels" :added="linesChart.added" :removed="linesChart.removed" :height="190" />
            </div>
            <div class="card p-5"><div class="font-medium text-[13px] mb-3">Languages <span class="text-[11px] text-muted font-normal">lines changed</span></div><BarList :items="languages" /></div>
          </div>
          <div class="mt-5 grid grid-cols-2 gap-5">
            <div class="card p-5"><div class="font-medium text-[13px] mb-3">Most edited files</div><BarList :items="hotFiles" :format="n => `${n} edit${n === 1 ? '' : 's'}`" /></div>
            <div class="card p-5">
              <div class="font-medium text-[13px] mb-3">Commands <span class="text-[11px] text-muted font-normal">{{ code.commands }} run · {{ pctOk(code.commands, code.commandErrors) }}% succeeded</span></div>
              <BarList :items="outcomes" />
              <div class="mt-5 font-medium text-[13px] mb-3">Git</div>
              <BarList :items="git" />
            </div>
          </div>
        </template>

        <div class="mt-5 grid grid-cols-2 gap-5">
          <div class="card p-5"><div class="font-medium text-[13px] mb-3">Projects</div><BarList :items="projects.map(p => ({ ...p, label: projectName(p.label) || p.label }))" @pick="l => (project = projects.find(p => projectName(p.label) === l)?.label ?? null)" /></div>
          <div class="card p-5"><div class="font-medium text-[13px] mb-3">Tools</div><BarList :items="tools" /></div>
        </div>

        <div class="mt-5 card overflow-hidden">
          <div class="flex items-center gap-3 px-4 py-3 border-b border-line">
            <div class="font-medium text-[13px]">Sessions</div>
            <div class="flex-1" />
            <input v-model="q" class="input !w-[340px] !py-1.5" placeholder="Filter, or press Enter for full-text search…" @keydown.enter="fullSearch" />
            <button class="btn !py-1.5" :disabled="searching" @click="fullSearch"><ThinkingOrb v-if="searching" :size="12" /> Search all</button>
          </div>
          <div class="grid grid-cols-[1fr_160px_110px_90px_90px_80px] gap-3 px-4 py-2 label border-b border-line">
            <span>Session</span><span>Project</span><span>Model</span><span class="text-right">Lines</span><span class="text-right">Tokens</span><span class="text-right">When</span>
          </div>
          <div v-if="!table.length" class="p-8 text-center text-muted text-[12.5px]">No sessions match.</div>
          <button v-for="s in table" :key="s.id" class="w-full grid grid-cols-[1fr_160px_110px_90px_90px_80px] gap-3 px-4 py-2.5 text-left border-b border-line/60 hover:bg-panel-2/60" @click="view(s)">
            <div class="min-w-0">
              <div class="flex items-center gap-1.5 text-[12.5px] font-medium">
                <span v-if="botOf(s)" :title="`Run by ${botOf(s)!.profile.name}`">{{ botOf(s)!.profile.avatar }}</span>
                <span class="truncate">{{ s.title || s.first_prompt || s.id }}</span>
                <span v-if="s.subagents" class="chip !py-0">🤖 {{ s.subagents }}</span>
                <span v-if="s.gone && s.archived === 'yes'" class="chip !py-0" title="Claude Code deleted the original. This is GhostTeam's archived copy: you can read and export it, not resume it.">🗄 archive only</span>
                <span v-else-if="s.gone" class="chip !py-0 !text-muted" title="Claude Code deleted this conversation after its cleanup period. GhostTeam kept its metrics, not its text.">📊 metrics only</span>
                <span v-else-if="s.archived === 'yes'" class="chip !py-0 !text-ok" title="Copied to .ghostteam/archive">🗄 archived</span>
                <span v-else-if="s.archived === 'stale'" class="chip !py-0 !text-warn" title="Archived, but the session changed since. Archive again to update the copy.">🗄 outdated copy</span>
              </div>
              <div class="text-[11px] text-muted truncate">{{ hitFor(s.id)?.snippet ?? (s.title ? s.first_prompt : '') }}</div>
            </div>
            <div class="text-[12px] truncate text-fg-2" :title="s.project">{{ projectName(s.project) }}<span v-if="s.branch" class="text-muted"> · {{ s.branch }}</span></div>
            <div class="text-[11.5px] text-fg-2 truncate">{{ Object.keys(s.by_model).map(modelShort).join(', ') }}</div>
            <div class="text-[11.5px] text-right tabular-nums"><template v-if="s.code?.lines.added || s.code?.lines.removed"><span class="text-ok">+{{ compact(s.code.lines.added) }}</span> <span class="text-bad">−{{ compact(s.code.lines.removed) }}</span></template><span v-else class="text-muted">–</span></div>
            <div class="text-[12px] text-right tabular-nums">{{ compact(s.tokens.input + s.tokens.output + s.tokens.cache_write) }}</div>
            <div class="text-[11.5px] text-right text-muted">{{ ago(s.last_ts) }}</div>
          </button>
        </div>
      </template>
    </div>

    <!-- session viewer drawer -->
    <Transition name="drawer">
      <div v-if="viewing" class="fixed inset-0 z-40 flex justify-end bg-black/30" @mousedown.self="viewing = null">
        <div class="w-[min(920px,90vw)] h-full bg-bg border-l border-line flex flex-col shadow-2xl">
          <div class="flex items-center gap-2 px-5 h-[56px] border-b border-line shrink-0">
            <div class="min-w-0 flex-1">
              <div class="font-medium text-[13.5px] truncate">{{ viewing.title || viewing.first_prompt }}</div>
              <div class="text-[11px] text-muted font-mono truncate">{{ viewing.project }} · {{ viewing.id }}</div>
            </div>
            <span v-if="viewing.gone" class="text-[11.5px] text-muted mr-1">Archived copy · Claude Code deleted the original</span>
            <button v-if="!viewing.gone && !otherProfile" class="btn btn-primary !py-1" @click="resume(viewing)">▶ Resume</button>
            <button class="btn !py-1" @click="exportIt(viewing)">Export to vault</button>
            <button v-if="!viewing.gone && !otherProfile" class="btn !py-1" @click="archive([viewing])">{{ viewing.archived === 'yes' ? '🗄 Archived ✓' : viewing.archived === 'stale' ? 'Update archive' : 'Archive raw' }}</button>
            <button class="btn btn-ghost !px-2" @click="viewing = null">✕</button>
          </div>
          <div class="flex-1 min-h-0">
            <TerminalPane v-if="resumed" :id="resumed" :alive="!!hive.sessions[resumed]?.alive" visible />
            <ChatView v-else-if="viewer" :items="viewer.items" :tick="viewerTick" avatar="✳️" color="#d97757" name="Claude" />
          </div>
        </div>
      </div>
    </Transition>
    <Transition name="drawer"><div v-if="toast" class="fixed bottom-5 left-1/2 -translate-x-1/2 z-50 card glass px-4 py-2 text-[12.5px]">{{ toast }}</div></Transition>
  </div>
</template>

<style scoped>
.drawer-enter-active, .drawer-leave-active { transition: opacity .2s; }
.drawer-enter-from, .drawer-leave-to { opacity: 0; }
</style>
