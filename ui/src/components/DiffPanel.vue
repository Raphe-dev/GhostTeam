<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { api, type Actor, type GitStatus } from '@/lib/api'
import { useHive } from '@/stores/hive'
import BotAvatar from './BotAvatar.vue'
import { ago } from '@/lib/format'
import { highlightLines } from '@/lib/highlight'
import { askMessage, refBlock, refLabel, type CodeRef } from '@/lib/codeAsk'

const props = defineProps<{ cwd: string; visible?: boolean; focus?: string | null; summary?: string }>()
const emit = defineEmits<{
  /** send this message to the bot now */
  (e: 'ask', message: string): void
  /** put this text in the chat box, to write more */
  (e: 'quote', text: string): void
}>()
const st = ref<GitStatus | null>(null)
const sel = ref<string | null>(null)
const diff = ref('')
const msg = ref('')
const busy = ref(false)
const confirmDiscard = ref<string | null>(null)
const err = ref('')
let timer = 0

// ── who changed what: a bot, another Claude session, or by hand ──
const hive = useHive()
const who = ref<Record<string, Actor[]>>({})
let whoKey = '', whoAt = 0
async function loadWho() {
  const s = st.value
  if (!s?.is_repo || !s.files.length) { who.value = {}; return }
  const key = s.root + '|' + s.files.map(f => `${f.path}:${f.added}:${f.removed}`).join(',')
  if (key === whoKey && Date.now() - whoAt < 20_000) return
  whoKey = key; whoAt = Date.now()
  who.value = await api.gitAttribution(s.root, s.files.map(f => f.path)).catch(() => who.value)
}
function actorTip(a: Actor) {
  const when = a.last ? ` · ${ago(a.last)}` : ''
  if (a.kind === 'bot') return `${hive.botById(a.bot ?? '')?.profile.name ?? a.bot}${a.shell ? ' (via a shell command)' : ` · ${a.edits} edit${a.edits === 1 ? '' : 's'}`}${when}`
  if (a.kind === 'claude') return `Another Claude Code session${a.cwd ? ` in ${a.cwd.split('/').slice(-2).join('/')}` : ''}${a.shell ? ' (via a shell command)' : ` · ${a.edits} edit${a.edits === 1 ? '' : 's'}`}${when}`
  return a.edits === 0 && a.last ? `Changed outside Claude (by hand, an editor, a formatter or a script)${when}` : 'Changed outside Claude (by hand, an editor, a formatter or a script)'
}
const tipOf = (path: string) => (who.value[path] ?? []).map(actorTip).join('\n')

async function refresh() {
  if (!props.cwd) return
  try {
    st.value = await api.gitStatus(props.cwd)
    loadWho()
    if (sel.value && !st.value.files.some(f => f.path === sel.value)) sel.value = null
    if (!sel.value && st.value.files.length) sel.value = st.value.files[0].path
    await loadDiff()
  } catch (e) { err.value = String(e) }
}
async function loadDiff() {
  if (!st.value?.is_repo || !sel.value) { diff.value = ''; code.value = null; return }
  const f = st.value.files.find(x => x.path === sel.value)
  diff.value = await api.gitDiff(st.value.root, sel.value, f?.status === 'untracked').catch(e => String(e))
  if (mode.value === 'code') await loadCode()
}
watch(sel, async f => {
  await nextTick()
  body.value?.querySelector(`[data-file="${CSS.escape(f ?? '')}"]`)?.scrollIntoView({ block: 'nearest' })
  await loadDiff(); scrollToChange()
})
watch(() => props.cwd, () => { sel.value = null; refresh() })
watch(() => props.focus, f => {
  if (!f || !st.value) return
  const rel = st.value.root && f.startsWith(st.value.root) ? f.slice(st.value.root.length + 1) : f
  if (st.value.files.some(x => x.path === rel)) { sel.value = rel; reveal(rel) }
})
watch(() => props.visible, v => v && refresh())
onMounted(() => { refresh(); timer = window.setInterval(() => props.visible && refresh(), 2500) })
onUnmounted(() => clearInterval(timer))

const rows = computed(() => {
  const out: { t: string; a?: number; b?: number; s: string }[] = []
  let a = 0, b = 0
  for (const l of diff.value.split('\n')) {
    if (l.startsWith('diff ') || l.startsWith('index ') || l.startsWith('--- ') || l.startsWith('+++ ') || l.startsWith('new file') || l.startsWith('deleted file')) continue
    const h = l.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)/)
    if (h) { a = +h[1]; b = +h[2]; out.push({ t: '@', s: l }); continue }
    if (l.startsWith('+')) out.push({ t: '+', b: b++, s: l.slice(1) })
    else if (l.startsWith('-')) out.push({ t: '-', a: a++, s: l.slice(1) })
    else if (l.startsWith('\\')) continue
    else if (out.length) out.push({ t: ' ', a: a++, b: b++, s: l.slice(1) })
  }
  return out
})

async function act(action: string, file?: string) {
  if (!st.value) return
  busy.value = true; err.value = ''
  try {
    await api.gitAction(st.value.root, action, file, action === 'commit' ? msg.value : undefined)
    if (action === 'commit') msg.value = ''
  } catch (e) { err.value = String(e) }
  confirmDiscard.value = null
  busy.value = false
  refresh()
}
// ── open in an IDE: the OS app picker the first time, then the app picked last (with "Choose…" to change) ──
const lastApp = ref(localStorage.getItem('hive.openWithApp') ?? '')
const appName = computed(() => lastApp.value.split('/').pop()?.replace(/\.app$/, '') ?? '')
// app: a path to use, or 'pick' for the system chooser
async function openWith(app: string | 'pick') {
  menu.value = false
  if (!st.value || !sel.value) return
  err.value = ''
  try {
    const used = await api.openWith(`${st.value.root}/${sel.value}`, st.value.root, app === 'pick' ? undefined : app)
    if (used) { lastApp.value = used; localStorage.setItem('hive.openWithApp', used) }
  } catch (e) {
    err.value = String(e)
    if (app === lastApp.value) { lastApp.value = ''; localStorage.removeItem('hive.openWithApp') }
  }
}
// installed editors, found by GhostTeam (the macOS picker misses many)
const menu = ref(false)
const editors = ref<{ name: string; path: string; icon: string | null }[] | null>(null)
const iconOf = (path: string) => editors.value?.find(e => e.path === path)?.icon
async function openMenu() {
  if (menu.value) { menu.value = false; return }
  menu.value = true
  if (!editors.value) editors.value = await api.listEditors().catch(() => [])
  if (!editors.value.length) openWith('pick') // nothing detected (or not macOS): straight to the system chooser
}
onMounted(() => { if (lastApp.value) api.listEditors().then(l => (editors.value = l)).catch(() => {}) })

// ── changed files as a folder tree (single-child folders are merged: src/components) ──
type F = GitStatus['files'][number]
type Dir = { name: string; path: string; dirs: Map<string, Dir>; files: F[]; added: number; removed: number }
const shut = reactive(new Set<string>(JSON.parse(localStorage.getItem('hive.diffShut') ?? '[]')))
function toggleDir(p: string) { shut.has(p) ? shut.delete(p) : shut.add(p); localStorage.setItem('hive.diffShut', JSON.stringify([...shut])) }
function reveal(file: string) {
  const parts = file.split('/')
  for (let i = 1; i < parts.length; i++) shut.delete(parts.slice(0, i).join('/'))
}
type TreeRow = { dir: true; d: Dir; depth: number } | { dir: false; f: F; depth: number }
const tree = computed<TreeRow[]>(() => {
  const root: Dir = { name: '', path: '', dirs: new Map(), files: [], added: 0, removed: 0 }
  for (const f of st.value?.files ?? []) {
    let d = root
    d.added += f.added; d.removed += f.removed
    const parts = f.path.split('/')
    parts.slice(0, -1).forEach((name, i) => {
      if (!d.dirs.has(name)) d.dirs.set(name, { name, path: parts.slice(0, i + 1).join('/'), dirs: new Map(), files: [], added: 0, removed: 0 })
      d = d.dirs.get(name)!
      d.added += f.added; d.removed += f.removed
    })
    d.files.push(f)
  }
  const out: TreeRow[] = []
  const walk = (d: Dir, depth: number) => {
    for (let c of [...d.dirs.values()].sort((a, b) => a.name.localeCompare(b.name))) {
      let name = c.name
      while (!c.files.length && c.dirs.size === 1) { c = [...c.dirs.values()][0]; name += '/' + c.name }
      out.push({ dir: true, d: { ...c, name }, depth })
      if (!shut.has(c.path)) walk(c, depth + 1)
    }
    for (const f of [...d.files].sort((a, b) => a.path.localeCompare(b.path))) out.push({ dir: false, f, depth })
  }
  walk(root, 0)
  return out
})
const fileName = (p: string) => p.split('/').pop()
const selFile = computed(() => st.value?.files.find(f => f.path === sel.value))

// ── draggable divider between the file list and the code ──
const body = ref<HTMLElement>()
const listH = ref(Number(localStorage.getItem('hive.diffListH')) || 170)
function startResize(e: PointerEvent) {
  const side = layout.value === 'side'
  const p0 = side ? e.clientX : e.clientY, s0 = side ? listW.value : listH.value
  const room = side ? (main.value?.clientWidth ?? 600) - 200 : (main.value?.clientHeight ?? 600) - 120
  const el = e.currentTarget as HTMLElement
  el.setPointerCapture(e.pointerId)
  document.body.classList.add(side ? 'hv-resizing-x' : 'hv-resizing')
  const move = (ev: PointerEvent) => {
    const v = Math.round(Math.min(room, Math.max(side ? 120 : 56, s0 + (side ? ev.clientX : ev.clientY) - p0)))
    side ? (listW.value = v) : (listH.value = v)
  }
  const up = () => {
    el.removeEventListener('pointermove', move)
    document.body.classList.remove('hv-resizing', 'hv-resizing-x')
    localStorage.setItem(side ? 'hive.diffListW' : 'hive.diffListH', String(side ? listW.value : listH.value))
  }
  el.addEventListener('pointermove', move)
  el.addEventListener('pointerup', up, { once: true })
}
// stacked (list above the code) or side by side (list on the left, like an IDE)
const layout = ref<'stack' | 'side'>(localStorage.getItem('hive.diffLayout') === 'side' ? 'side' : 'stack')
watch(layout, v => localStorage.setItem('hive.diffLayout', v))
const listW = ref(Number(localStorage.getItem('hive.diffListW')) || 220)
const main = ref<HTMLElement>()
// the commit box can be folded away
const commitShut = ref(localStorage.getItem('hive.diffCommitShut') === '1')
watch(commitShut, v => localStorage.setItem('hive.diffCommitShut', v ? '1' : ''))
const stagedCount = computed(() => st.value?.files.filter(f => f.staged).length ?? 0)

function resetSplit() {
  if (layout.value === 'side') { listW.value = 220; localStorage.setItem('hive.diffListW', '220') }
  else { listH.value = 170; localStorage.setItem('hive.diffListH', '170') }
}

// ── Diff view (+/−) or Code view (the whole file, syntax-coloured, changed lines marked) ──
const mode = ref<'diff' | 'code'>(localStorage.getItem('hive.diffMode') === 'code' ? 'code' : 'diff')
watch(mode, async m => { localStorage.setItem('hive.diffMode', m); if (m === 'code') await loadCode(); scrollToChange() })
const code = ref<{ path: string; text: string; lines: string[] } | null>(null)
const codeErr = ref('')
async function loadCode() {
  if (!st.value || !sel.value) return
  const f = st.value.files.find(x => x.path === sel.value)
  if (f?.status === 'deleted') { code.value = null; codeErr.value = 'This file was deleted. Switch to Diff to see what it contained.'; return }
  try {
    const v = await api.fsRead(`${st.value.root}/${sel.value}`)
    if (v.text == null) { code.value = null; codeErr.value = v.kind === 'too_large' ? 'This file is too large to show here.' : 'GhostTeam can’t show this kind of file as code.'; return }
    codeErr.value = ''
    if (code.value?.path === sel.value && code.value.text === v.text) return
    code.value = { path: sel.value, text: v.text, lines: highlightLines(v.text, sel.value) }
  } catch (e) { code.value = null; codeErr.value = String(e) }
}
// new-file line numbers that were added, and where lines were removed (shown as a red notch)
const marks = computed(() => {
  const added = new Set<number>(), removedBefore = new Map<number, number>()
  for (const r of rows.value) {
    if (r.t === '+' && r.b) added.add(r.b)
    if (r.t === '-' && r.a) { const at = nextNew(r); removedBefore.set(at, (removedBefore.get(at) ?? 0) + 1) }
  }
  return { added, removedBefore }
})
// the new-file line a removed row sits before
function nextNew(r: (typeof rows.value)[number]) {
  const i = rows.value.indexOf(r)
  for (let j = i + 1; j < rows.value.length; j++) if (rows.value[j].b) return rows.value[j].b!
  return (code.value?.lines.length ?? 0) + 1
}
const scroller = ref<HTMLElement>()
async function scrollToChange() {
  await nextTick()
  const el = scroller.value
  if (!el) return
  if (mode.value === 'diff') { el.scrollTop = 0; return }
  const first = el.querySelector('[data-changed]') as HTMLElement | null
  el.scrollTop = first ? Math.max(0, first.offsetTop - 60) : 0
}
// ── select code, then "Chat about this" ──
const ask = ref<null | { ref: CodeRef; x: number; y: number; open: boolean; text: string }>(null)
const askInput = ref<HTMLTextAreaElement>()
const MAX_LINES = 200

function onSelect() {
  // let the selection settle (a click inside the selection clears it a tick later)
  setTimeout(() => {
    const s = window.getSelection()
    const el = scroller.value
    if (!s || s.isCollapsed || !el || !st.value || !sel.value || !el.contains(s.anchorNode) || !el.contains(s.focusNode)) {
      if (!ask.value?.open) ask.value = null
      return
    }
    const r = selectionRef(s)
    if (!r) return
    const box = s.getRangeAt(0).getBoundingClientRect()
    const x = Math.min(window.innerWidth - 170, Math.max(170, box.left + box.width / 2))
    const y = Math.min(window.innerHeight - 140, box.bottom + 8)
    ask.value = { ref: r, x, y, open: false, text: '' }
  })
}

function selectionRef(s: Selection): CodeRef | null {
  const at = (n: Node | null) => (n instanceof Element ? n : n?.parentElement)?.closest('[data-row],[data-line]') as HTMLElement | null
  const a = at(s.anchorNode), b = at(s.focusNode)
  if (!a || !b) return null
  const root = st.value!.root
  // relative when the bot works at the repo root, else the full path so it can't be misread
  const path = props.cwd.replace(/\/$/, '') === root ? sel.value! : `${root}/${sel.value}`
  if (mode.value === 'code') {
    let [from, to] = [Number(a.dataset.line), Number(b.dataset.line)].sort((x, y) => x - y)
    to = Math.min(to, from + MAX_LINES - 1)
    const lines = code.value?.text.split('\n') ?? []
    return { path, from, to, snippet: lines.slice(from - 1, to).join('\n'), kind: 'code' }
  }
  let [i, j] = [Number(a.dataset.row), Number(b.dataset.row)].sort((x, y) => x - y)
  j = Math.min(j, i + MAX_LINES - 1)
  const picked = rows.value.slice(i, j + 1).filter(r => r.t !== '@')
  if (!picked.length) return null
  const nums = picked.map(r => r.b).filter((n): n is number => !!n)
  const old = !nums.length
  const used = old ? picked.map(r => r.a).filter((n): n is number => !!n) : nums
  return {
    path, kind: 'diff', old, around: !old && picked.some(r => r.t === '-'),
    from: Math.min(...used), to: Math.max(...used),
    snippet: picked.map(r => (r.t === ' ' ? ' ' : r.t) + r.s).join('\n'),
  }
}

async function openAsk() {
  if (!ask.value) return
  ask.value.open = true
  await nextTick()
  askInput.value?.focus()
}
function sendAsk() {
  const a = ask.value
  if (!a || !a.text.trim()) return
  emit('ask', askMessage(a.ref, a.text))
  closeAsk()
}
function quoteAsk() {
  if (!ask.value) return
  emit('quote', refBlock(ask.value.ref) + '\n\n')
  closeAsk()
}
function closeAsk() { ask.value = null; window.getSelection()?.removeAllRanges() }
function onAskKey(e: KeyboardEvent) {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); sendAsk() }
  if (e.key === 'Escape') { e.preventDefault(); closeAsk() }
}
// the selection's position goes stale once the code scrolls or another file opens
watch([sel, mode], () => (ask.value = null))
function onScroll() { if (ask.value && !ask.value.open) ask.value = null }
function onDocDown(e: MouseEvent) {
  if (ask.value?.open && !(e.target as HTMLElement).closest('.ask-pop')) ask.value = null
}
onMounted(() => document.addEventListener('mousedown', onDocDown))
onUnmounted(() => document.removeEventListener('mousedown', onDocDown))

const statusColor: Record<string, string> = { modified: '#e5c07b', added: '#98c379', untracked: '#98c379', deleted: '#e06c75', renamed: '#61afef' }
</script>

<template>
  <div class="h-full flex flex-col">
    <div v-if="!st" class="p-6 text-muted">Loading…</div>
    <div v-else-if="!st.is_repo" class="p-6 text-[12.5px] text-muted">
      <div class="text-2xl mb-2">🌱</div>
      <div class="font-medium text-fg">Not a git repository</div>
      <div class="mt-1">This bot works in <span class="font-mono">{{ cwd }}</span>. Point it at a repo in the bot's settings to see live diffs here.</div>
    </div>
    <template v-else>
      <div class="flex items-center gap-2 px-3 py-2 border-b border-line text-[12px]">
        <span class="chip font-mono">⎇ {{ st.branch }}</span>
        <span v-if="st.ahead" class="chip">↑{{ st.ahead }}</span>
        <span class="text-ok font-mono">+{{ st.added }}</span><span class="text-bad font-mono">−{{ st.removed }}</span>
        <span class="text-muted">{{ st.files.length }} file{{ st.files.length === 1 ? '' : 's' }}</span>
        <div class="flex-1" />
        <div class="seg" title="Layout">
          <button :class="{ on: layout === 'stack' }" title="Stacked: files above the code" @click="layout = 'stack'">
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3"><rect x="1.5" y="1.5" width="11" height="11" rx="2" /><path d="M1.5 6h11" /></svg>
          </button>
          <button :class="{ on: layout === 'side' }" title="Side by side: files on the left, like an IDE" @click="layout = 'side'">
            <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3"><rect x="1.5" y="1.5" width="11" height="11" rx="2" /><path d="M5.5 1.5v11" /></svg>
          </button>
        </div>
        <button class="btn btn-ghost !py-0.5 !px-2" title="Refresh" @click="refresh">⟳</button>
      </div>
      <div v-if="!st.files.length" class="flex-1 grid place-items-center text-muted text-[12.5px]">
        <div class="text-center"><div class="text-2xl mb-1">✨</div>Working tree clean</div>
      </div>
      <div v-else ref="body" class="flex-1 min-h-0 flex flex-col">
       <div ref="main" class="flex-1 min-h-0 flex" :class="layout === 'side' ? 'flex-row' : 'flex-col'">
        <!-- changed files, as a tree -->
        <div class="shrink-0 overflow-y-auto py-1" :class="layout === 'side' ? 'border-r-0' : ''" :style="layout === 'side' ? { width: listW + 'px' } : { height: listH + 'px' }">
          <template v-for="r in tree" :key="r.dir ? 'd:' + r.d.path : r.f.path">
            <div v-if="r.dir" class="flex items-center gap-1.5 pr-3 h-[22px] text-[12px] cursor-pointer hover:bg-panel-2/60 select-none"
                 :style="{ paddingLeft: 6 + r.depth * 10 + 'px' }" @click="toggleDir(r.d.path)">
              <svg class="chev shrink-0 text-muted" :class="{ shut: shut.has(r.d.path) }" width="10" height="10" viewBox="0 0 10 10"><path d="M2.5 3.5 5 6l2.5-2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
              <span class="text-[12px]">{{ shut.has(r.d.path) ? '📁' : '📂' }}</span>
              <span class="truncate font-mono flex-1 min-w-0 text-fg-2" :title="r.d.path">{{ r.d.name }}</span>
              <span v-if="shut.has(r.d.path)" class="font-mono text-[10.5px] text-ok">+{{ r.d.added }}</span>
              <span v-if="shut.has(r.d.path)" class="font-mono text-[10.5px] text-bad">−{{ r.d.removed }}</span>
            </div>
            <div v-else :data-file="r.f.path" class="flex items-center gap-1.5 pr-3 h-[22px] text-[12px] cursor-pointer select-none"
                 :style="{ paddingLeft: 8 + r.depth * 10 + 'px' }"
                 :class="sel === r.f.path ? 'bg-panel-2' : 'hover:bg-panel-2/60'" :title="tipOf(r.f.path) || r.f.path" @click="sel = r.f.path">
              <span class="who">
                <template v-for="(a, i) in (who[r.f.path] ?? []).slice(0, 2)" :key="i">
                  <BotAvatar v-if="a.kind === 'bot'" :bot="a.bot!" :size="16" still :halo="false" class="who-i" />
                  <svg v-else-if="a.kind === 'claude'" class="who-i" width="14" height="14" viewBox="0 0 16 16"><g stroke="#D97757" stroke-width="2.1" stroke-linecap="round"><path d="M8 1.8v12.4M1.8 8h12.4M3.6 3.6l8.8 8.8M12.4 3.6l-8.8 8.8" /></g></svg>
                  <span v-else class="who-i text-[11px] leading-none">✍️</span>
                </template>
              </span>
              <span class="truncate font-mono flex-1 min-w-0" :style="{ color: r.f.status === 'modified' ? undefined : statusColor[r.f.status] }" :class="r.f.status === 'deleted' ? 'line-through opacity-70' : ''">{{ fileName(r.f.path) }}</span>
              <span v-if="r.f.staged" class="text-[9.5px] text-accent uppercase tracking-wide" title="Staged">S</span>
              <span class="font-mono text-[10.5px] text-ok">+{{ r.f.added }}</span>
              <span class="font-mono text-[10.5px] text-bad">−{{ r.f.removed }}</span>
            </div>
          </template>
        </div>

        <!-- drag to resize -->
        <div :class="layout === 'side' ? 'splitter-x' : 'splitter'" title="Drag to resize · double-click to reset" @pointerdown.prevent="startResize" @dblclick="resetSplit" />

        <div class="flex-1 min-h-0 min-w-0 flex flex-col">
        <div class="flex items-center gap-1.5 px-3 py-1 border-b border-line text-[11px] text-muted">
          <span class="truncate font-mono min-w-0" :title="sel ?? ''">{{ layout === 'side' ? fileName(sel ?? '') : sel }}</span>
          <template v-if="selFile">
            <button class="mini" :title="selFile.staged ? 'Unstage this file' : 'Stage this file'" @click="act(selFile.staged ? 'unstage' : 'stage', selFile.path)">{{ selFile.staged ? 'Unstage' : 'Stage' }}</button>
            <button v-if="confirmDiscard !== selFile.path" class="mini" title="Discard this file's changes" @click="confirmDiscard = selFile.path">Discard</button>
            <button v-else class="mini !text-bad !border-bad/50" @click="act('discard', selFile.path)" @mouseleave="confirmDiscard = null">Discard changes?</button>
          </template>
          <div class="flex-1" />
          <div class="seg">
            <button :class="{ on: mode === 'diff' }" title="What changed, in red and green" @click="mode = 'diff'">Diff</button>
            <button :class="{ on: mode === 'code' }" title="The whole file with syntax colours; changed lines marked" @click="mode = 'code'">Code</button>
          </div>
          <div class="relative flex">
            <button v-if="lastApp" class="btn btn-ghost !py-0 !px-1.5 text-[11px] !rounded-r-none gap-1" :title="`Open in ${appName}`" @click="openWith(lastApp)">
              <img v-if="iconOf(lastApp)" :src="iconOf(lastApp)!" class="w-3.5 h-3.5" alt="" />Open in {{ appName }}
            </button>
            <button class="btn btn-ghost !py-0 text-[11px]" :class="lastApp ? '!px-1 !rounded-l-none' : '!px-1.5'" :title="lastApp ? 'Open with another app…' : 'Pick an IDE or editor to open this file'" @click="openMenu">{{ lastApp ? '▾' : 'Open with IDE…' }}</button>
            <div v-if="menu" class="fixed inset-0 z-30" @click="menu = false" />
            <div v-if="menu" class="editors card glass">
              <div v-if="!editors" class="px-3 py-2 text-muted font-sans">Looking for editors…</div>
              <button v-for="e in editors ?? []" :key="e.path" :title="e.path" @click="openWith(e.path)">
                <img v-if="e.icon" :src="e.icon" class="w-5 h-5" alt="" /><span v-else class="w-5 h-5 grid place-items-center rounded bg-panel-2 text-[10px]">{{ e.name[0] }}</span>
                <span class="flex-1 truncate">{{ e.name }}</span><span v-if="e.path === lastApp" class="text-accent">✓</span>
              </button>
              <div v-if="editors?.length" class="my-1 border-t border-line" />
              <button v-if="editors" @click="openWith('pick')"><span class="w-5 h-5 grid place-items-center text-muted">…</span><span class="flex-1">Other app…</span></button>
            </div>
          </div>
        </div>

        <div ref="scroller" class="flex-1 overflow-auto font-mono text-[11.5px] leading-[1.6] selectable" @mouseup="onSelect" @keyup.shift="onSelect" @scroll.passive="onScroll">
          <template v-if="mode === 'diff'">
            <div v-for="(r, i) in rows" :key="i" :data-row="i" class="flex whitespace-pre" :class="{
              'bg-[#98c37914]': r.t === '+', 'bg-[#e06c7514]': r.t === '-', 'bg-panel-2 text-info': r.t === '@' }">
              <span class="w-10 shrink-0 text-right pr-2 text-muted/70 select-none">{{ r.a ?? '' }}</span>
              <span class="w-10 shrink-0 text-right pr-2 text-muted/70 select-none">{{ r.b ?? '' }}</span>
              <span class="w-4 shrink-0 select-none" :class="r.t === '+' ? 'text-ok' : r.t === '-' ? 'text-bad' : 'text-muted'">{{ r.t === '@' ? '' : r.t }}</span>
              <span :class="r.t === '+' ? 'text-[#a9d18e]' : r.t === '-' ? 'text-[#e88a92]' : ''">{{ r.s }}</span>
            </div>
          </template>
          <template v-else>
            <div v-if="codeErr" class="p-6 text-center font-sans text-[12.5px] text-muted">{{ codeErr }}</div>
            <div v-else-if="!code" class="p-4 font-sans text-muted text-[12px]">Opening…</div>
            <div v-for="(l, i) in code?.lines ?? []" v-else :key="i" :data-line="i + 1" class="cl" :data-changed="marks.added.has(i + 1) || marks.removedBefore.has(i + 1) ? '' : undefined"
                 :class="{ add: marks.added.has(i + 1), del: marks.removedBefore.has(i + 1) }"
                 :title="marks.removedBefore.has(i + 1) ? `${marks.removedBefore.get(i + 1)} line(s) removed above` : undefined">
              <span class="ln">{{ i + 1 }}</span><span class="tx" v-html="l || ' '" />
            </div>
          </template>
        </div>
        </div>
       </div>
        <!-- fold the commit box -->
        <button class="fold" :title="commitShut ? 'Show the commit box' : 'Hide the commit box'" @click="commitShut = !commitShut">
          <svg class="chev" :class="{ up: commitShut }" width="10" height="10" viewBox="0 0 10 10"><path d="M2.5 3.5 5 6l2.5-2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
          <span v-if="commitShut">Commit<template v-if="stagedCount"> · {{ stagedCount }} staged</template></span>
        </button>
        <div v-if="err && commitShut" class="px-3 pb-2 text-bad text-[11.5px] font-mono whitespace-pre-wrap">{{ err }}</div>
        <div v-show="!commitShut" class="px-2.5 pb-2.5 pt-1 space-y-2">
          <div v-if="err" class="text-bad text-[11.5px] font-mono whitespace-pre-wrap">{{ err }}</div>
          <textarea v-model="msg" rows="2" class="input font-mono !text-[12px] resize-none" :placeholder="summary ? summary.slice(0, 72) : 'Commit message'" />
          <div class="flex gap-2">
            <button class="btn" :disabled="busy" @click="act('stage_all')">Stage all</button>
            <div class="flex-1" />
            <button class="btn btn-primary" :disabled="busy || (!msg.trim() && !summary)" @click="msg = msg.trim() || (summary ?? '').slice(0, 72); act('commit')">Commit staged</button>
          </div>
        </div>
      </div>
    </template>

    <!-- "Chat about this", under the selection -->
    <Teleport to="body">
      <Transition name="ask">
        <div v-if="ask" class="ask-pop" :style="{ left: ask.x + 'px', top: ask.y + 'px' }" @mousedown.stop>
          <button v-if="!ask.open" class="ask-btn" @mousedown.prevent @click="openAsk">
            <span>💬</span> Chat about this <span class="text-muted font-normal">· {{ ask.ref.from === ask.ref.to ? `L${ask.ref.from}` : `L${ask.ref.from}–${ask.ref.to}` }}</span>
          </button>
          <div v-else class="ask-card card glass">
            <div class="text-[11px] text-muted truncate font-mono" v-text="refLabel(ask.ref).replaceAll('`', '')" />
            <textarea ref="askInput" v-model="ask.text" rows="2" class="input !text-[12.5px] resize-none mt-1.5" placeholder="What should change here?  (Enter to send)" @keydown="onAskKey" />
            <div class="flex items-center gap-2 mt-2">
              <button class="text-[11.5px] text-muted hover:text-fg" title="Put this code in the chat box, to write a longer message" @click="quoteAsk">Add to message</button>
              <div class="flex-1" />
              <button class="btn btn-ghost !py-0.5 text-[12px]" @click="closeAsk">Cancel</button>
              <button class="btn btn-primary !py-0.5 text-[12px]" :disabled="!ask.text.trim()" @click="sendAsk">Send</button>
            </div>
          </div>
        </div>
      </Transition>
    </Teleport>
  </div>
</template>

<style scoped>
.chev { transition: transform .15s; }
.chev.shut { transform: rotate(-90deg); }
.splitter-x { position: relative; flex: none; width: 7px; margin: 0 -3px; z-index: 2; cursor: col-resize; }
.splitter-x::after { content: ''; position: absolute; top: 0; bottom: 0; left: 3px; width: 1px; background: var(--hv-line); transition: background .15s, width .15s, left .15s; }
.splitter-x:hover::after { background: var(--hv-accent); width: 3px; left: 2px; }
.fold { position: relative; flex: none; display: flex; align-items: center; justify-content: center; gap: 6px; height: 16px; border-top: 1px solid var(--hv-line);
  font-size: 10.5px; color: var(--hv-muted); }
.fold:hover { color: var(--hv-fg); background: var(--hv-panel-2); }
.fold .chev.up { transform: rotate(180deg); }
.splitter { position: relative; flex: none; height: 7px; margin: -3px 0; z-index: 2; cursor: row-resize; }
.splitter::after { content: ''; position: absolute; left: 0; right: 0; top: 3px; height: 1px; background: var(--hv-line); transition: background .15s, height .15s, top .15s; }
.splitter:hover::after { background: var(--hv-accent); height: 3px; top: 2px; }
.editors { position: absolute; right: 0; top: calc(100% + 4px); z-index: 40; min-width: 200px; max-height: 320px; overflow-y: auto; padding: 4px; font-family: var(--font-sans, inherit); }
.editors button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 5px 8px; border-radius: 6px; font-size: 12.5px; color: var(--hv-fg); text-align: left; }
.editors button:hover { background: var(--hv-panel-2); }
.who { flex: none; display: flex; align-items: center; width: 22px; }
.who-i { flex: none; }
.who-i + .who-i { margin-left: -7px; filter: drop-shadow(-1px 0 0 var(--hv-panel)); }
.mini { flex: none; padding: 0 6px; border-radius: 5px; border: 1px solid var(--hv-line); font-size: 10.5px; line-height: 16px; color: var(--hv-fg-2); }
.mini:hover { color: var(--hv-fg); background: var(--hv-panel-2); }
.seg { display: flex; padding: 1px; border-radius: 7px; border: 1px solid var(--hv-line); background: var(--hv-bg-2); }
.seg button { padding: 0 8px; border-radius: 5px; font-size: 11px; line-height: 18px; color: var(--hv-muted); }
.seg button.on { background: var(--hv-panel-2); color: var(--hv-fg); }
.cl { display: flex; white-space: pre; border-left: 3px solid transparent; }
.cl.add { background: #98c37910; border-left-color: #98c379; }
.cl.del { box-shadow: inset 0 2px 0 -0.5px #e06c75; }
.cl.del:not(.add) { border-left-color: #e06c7599; }
.ln { width: 3.2em; flex: none; text-align: right; padding-right: 12px; color: var(--hv-muted); opacity: .6; user-select: none; }
.cl.add .ln { color: #98c379; opacity: .9; }
.tx { padding-right: 12px; }
.ask-pop { position: fixed; z-index: 70; transform: translateX(-50%); }
.ask-btn { display: inline-flex; align-items: center; gap: 6px; padding: 5px 11px; border-radius: 999px; font-size: 12px; font-weight: 500; white-space: nowrap;
  background: var(--hv-panel); border: 1px solid var(--hv-line-2); color: var(--hv-fg); box-shadow: 0 6px 20px rgba(0, 0, 0, .22); transition: transform .12s, border-color .15s; }
.ask-btn:hover { transform: translateY(-1px); border-color: color-mix(in srgb, var(--hv-accent) 60%, var(--hv-line-2)); }
.ask-card { width: 320px; padding: 10px; box-shadow: 0 10px 30px rgba(0, 0, 0, .28); }
.ask-enter-active { transition: opacity .12s, transform .16s cubic-bezier(.3, 1.4, .5, 1); }
.ask-enter-from { opacity: 0; transform: translate(-50%, -4px) scale(.96); }
</style>
<style>
.hv-resizing, .hv-resizing * { cursor: row-resize !important; user-select: none !important; }
.hv-resizing-x, .hv-resizing-x * { cursor: col-resize !important; user-select: none !important; }
</style>
