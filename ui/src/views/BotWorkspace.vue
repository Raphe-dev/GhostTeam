<script setup lang="ts">
import LimitNotice from '@/components/LimitNotice.vue'
import { computed, reactive, ref, watch, onMounted, onUnmounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { useHive } from '@/stores/hive'
import { api } from '@/lib/api'
import BotAvatar from '@/components/BotAvatar.vue'
import StatusPill from '@/components/StatusPill.vue'
import ChatView from '@/components/ChatView.vue'
import Composer from '@/components/Composer.vue'
import TerminalPane from '@/components/TerminalPane.vue'
import DiffPanel from '@/components/DiffPanel.vue'
import MemoryPanel from '@/components/MemoryPanel.vue'
import ReportsPanel from '@/components/ReportsPanel.vue'
import BrowserPanel from '@/components/BrowserPanel.vue'
import BotSchedules from '@/components/BotSchedules.vue'
import FilesPanel from '@/components/FilesPanel.vue'
import SessionsPanel from '@/components/SessionsPanel.vue'
import BotEditor from '@/components/BotEditor.vue'
import Icon from '@/components/Icon.vue'
import { compact, modelShort, usd } from '@/lib/format'
import { useVoiceCompanion } from '@/lib/voiceCompanion'
import { stopSpeaking } from '@/lib/voice'

const hive = useHive()
const route = useRoute()
const router = useRouter()
const id = computed(() => decodeURIComponent(String(route.params.id ?? '')))
watch(id, v => hive.setViewing(v), { immediate: true })
onUnmounted(() => hive.setViewing(null))
const bot = computed(() => hive.botById(id.value))
const status = computed(() => hive.statusOf(id.value))
const st = computed(() => hive.statuses[id.value])
const session = computed(() => hive.sessions[id.value])
const alive = computed(() => !!session.value?.alive)
const t = computed(() => { void hive.transcriptTick[id.value]; return hive.transcript(id.value) })
const items = computed(() => { void hive.transcriptTick[id.value]; return t.value.items })
const cwd = computed(() => session.value?.cwd || bot.value?.resolved_cwd || '')
// voice on: "on it", short spoken updates while it works, and the reply read aloud
const companion = useVoiceCompanion({ bot: id, items, status, tool: computed(() => st.value?.tool) })

type Tab = 'terminal' | 'sessions' | 'files' | 'diff' | 'memory' | 'reports' | 'schedules' | 'browser'
const tabs: { id: Tab; label: string; icon: string }[] = [
  { id: 'files', label: 'Files', icon: 'vault' }, { id: 'diff', label: 'Diff', icon: 'diff' }, { id: 'memory', label: 'Memory', icon: 'brain' }, { id: 'sessions', label: 'Sessions', icon: 'refresh' },
  { id: 'reports', label: 'Reports', icon: 'file' }, { id: 'schedules', label: 'Schedules', icon: 'clock' },
  { id: 'browser', label: 'Browser', icon: 'globe' }, { id: 'terminal', label: 'Console', icon: 'terminal' },
]
const tabByBot = reactive<Record<string, Tab>>({})
const tab = computed({ get: () => tabByBot[id.value] ?? 'diff', set: v => (tabByBot[id.value] = v) })
// The chat is the main surface; the side panel (diff, memory, console…) opens on demand and remembers your choice.
const panelOpen = ref(localStorage.getItem('hive.panelOpen') === '1')
watch(panelOpen, v => localStorage.setItem('hive.panelOpen', v ? '1' : '0'))
function openSessions() { tab.value = 'sessions'; panelOpen.value = true }
// how full the current conversation is (the header pill turns amber past half)
const ctxWin = computed(() => hive.windowFor(id.value))
const ctxPct = computed(() => (ctxWin.value ? (t.value.context / ctxWin.value) * 100 : 0))
// read the real auto-compact window for this bot's model (cached; re-read when the model changes)
watch(() => [id.value, bot.value?.profile.model], () => { if (bot.value) { if (hive.ctxWindows[id.value]?.w) delete hive.ctxWindows[id.value]; hive.checkWindow(id.value) } }, { immediate: true })
function openConsole() { tab.value = 'terminal'; panelOpen.value = true }
const panelW = ref(Number(localStorage.getItem('hive.panelW') ?? 480))
// the chat always keeps room: a width saved on a bigger screen (or dragged wide) never squeezes it out
const CHAT_MIN = 420
const room = ref(0)
const body = ref<HTMLElement>()
let ro: ResizeObserver | undefined
onMounted(() => { ro = new ResizeObserver(([e]) => (room.value = e.contentRect.width)); watch(body, el => { ro?.disconnect(); if (el) ro?.observe(el) }, { immediate: true }) })
onUnmounted(() => ro?.disconnect())
const shownW = computed(() => (room.value ? Math.max(340, Math.min(panelW.value, room.value - CHAT_MIN)) : panelW.value))
const diffFocus = ref<string | null>(null)
const fileFocus = ref<string | null>(null)
const editing = ref(false)
const err = ref('')
const composer = ref<InstanceType<typeof Composer>>()

watch(id, async v => {
  err.value = ''
  if (v && hive.botById(v) && !hive.transcript(v).items.length) await hive.loadTranscript(v).catch(() => {})
}, { immediate: true })

async function start(fresh = false) {
  err.value = ''
  try { await hive.start(id.value, { fresh }) } catch (e) { err.value = String(e) }
}
async function stop() { companion.hush(); await api.stopSession(id.value).catch(e => (err.value = String(e))) }
async function send(text: string) {
  err.value = ''
  stopSpeaking()
  try { await hive.send(id.value, text) } catch (e) { err.value = String(e) }
}
function interrupt() { companion.hush(); hive.interrupt(id.value) }
function openDiff(file: string) { tab.value = 'diff'; panelOpen.value = true; diffFocus.value = file }
function openFile(file: string) { tab.value = 'files'; panelOpen.value = true; fileFocus.value = null; requestAnimationFrame(() => (fileFocus.value = file)) }

function startDrag(e: MouseEvent) {
  const x0 = e.clientX, w0 = shownW.value
  const move = (ev: MouseEvent) => { panelW.value = Math.max(340, Math.min(room.value - CHAT_MIN, w0 - (ev.clientX - x0))) }
  const up = () => { window.removeEventListener('mousemove', move); window.removeEventListener('mouseup', up); localStorage.setItem('hive.panelW', String(panelW.value)) }
  window.addEventListener('mousemove', move); window.addEventListener('mouseup', up)
}

const lastSummary = computed(() => {
  const last = [...items.value].reverse().find(i => i.kind === 'text') as any
  return last?.text?.split('\n').find((l: string) => l.trim())?.replace(/[#*`]/g, '').trim() ?? ''
})
const suggestions = computed(() => {
  const b = bot.value?.profile
  if (!b) return []
  if (b.orchestrator) return ['Create a bot that reviews my code changes', 'Set up a team to build a landing page', 'Plan my week of work from my vault notes']
  if (/review/i.test(b.role)) return ['Review the uncommitted changes in this repo', 'Audit this repo for security issues']
  if (/research/i.test(b.role)) return ['Research the best local-first sync engines and write a brief', 'Summarise the PDFs in Files/']
  if (/ops|brief|schedul/i.test(b.role)) return ['Write today’s brief: what changed in my repos?', 'Check outdated dependencies and report']
  return ['Read this repo and tell me how it is organised', 'Find and fix a failing test', 'Update your MEMORY.md with this project’s conventions']
})
const intro = computed(() => bot.value?.profile.orchestrator ? ORCHESTRATOR_INTRO : undefined)
const ORCHESTRATOR_INTRO = `Hi, I'm the Orchestrator 👻, your team lead: tell me what you want done and I'll plan it and hand each piece to the right bot.

While you settle in, take a look at the [Claude Code Manager](#/manager): fun metrics about your Claude Code usage, plus all your past sessions to search, resume and archive.

Ready to build your crew? Ask me to create bots and teams for you (just describe what you need), or make them yourself: [create a bot](#new-bot) or [create a team](#new-team).`
function onWikilink(target: string) {
  const b = hive.bots.find(x => x.profile.name.toLowerCase() === target.toLowerCase())
  if (b) router.push(`/bot/${encodeURIComponent(b.id)}`)
  else router.push({ name: 'vault', query: { find: target } })
}
</script>

<template>
  <div v-if="!bot" class="h-full grid place-items-center text-muted">Bot not found.</div>
  <div v-else class="h-full flex flex-col">
    <!-- header -->
    <header class="drag h-[52px] shrink-0 flex items-center gap-3 px-5 border-b border-line relative">
      <div v-if="status === 'working'" class="hv-scanbar absolute inset-x-0 bottom-[-1px]" />
      <button class="no-drag rounded-full transition-transform hover:scale-105" title="Edit bot" @click="editing = true"><BotAvatar :bot="bot.id" :size="38" /></button>
      <div class="min-w-0">
        <div class="flex items-center gap-2">
          <span class="font-semibold text-[14px]">{{ bot.profile.name }}</span>
          <StatusPill :status="hive.shownStatus(id)" />
        </div>
        <div class="text-[11.5px] text-muted truncate max-w-[420px]">{{ t.title || bot.profile.role }}</div>
      </div>
      <div class="flex-1" />
      <div class="no-drag flex items-center gap-1.5">
        <button v-if="t.context" class="chip hover:!border-accent/50 transition-colors" :class="ctxPct >= 50 ? '!text-warn !border-warn/40' : ''" :title="`Current session: ${compact(t.context)} tokens re-read on every message${ctxWin ? ` (${Math.round(ctxPct)}% of the ${compact(ctxWin)} before Claude Code compacts)` : ''}. Click to manage sessions.`" @click="openSessions">ctx {{ compact(t.context) }}</button>
        <span v-if="t.cost" class="chip" title="Session cost reported by Claude Code (API-equivalent)">{{ usd(t.cost) }}</span>
        <span v-if="t.model || bot.profile.model" class="chip">◆ {{ modelShort(t.model || bot.profile.model) }}</span>
        <button class="btn btn-ghost !px-2" title="Reveal working folder" @click="revealItemInDir(cwd)">📁 <span class="font-mono text-[11.5px] max-w-[140px] truncate">{{ cwd.split('/').pop() }}</span></button>
        <template v-if="alive">
          <button class="btn !py-1" @click="stop"><Icon name="stop" :size="12" /> Stop</button>
        </template>
        <template v-else>
          <button class="btn btn-primary !py-1" @click="start(false)"><Icon name="play" :size="12" /> {{ bot.has_session ? 'Resume' : 'Start' }}</button>
          <button v-if="bot.has_session" class="btn !py-1" title="Start a fresh conversation" @click="start(true)">New session</button>
        </template>
        <button class="btn btn-ghost !px-2" title="Edit bot" @click="editing = true"><Icon name="edit" :size="15" /></button>
        <button class="btn btn-ghost !px-2" :class="{ '!text-accent': panelOpen && tab === 'terminal' }" title="Claude Code console" @click="panelOpen && tab === 'terminal' ? (panelOpen = false) : openConsole()">
          <Icon name="terminal" :size="15" />
        </button>
        <button class="btn btn-ghost !px-2" :title="panelOpen ? 'Hide panel' : 'Show panel'" @click="panelOpen = !panelOpen">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M15 4v16" /></svg>
        </button>
      </div>
    </header>

    <div ref="body" class="flex-1 min-h-0 flex">
      <!-- chat -->
      <section class="flex-1 min-w-0 flex flex-col" data-zoom-zone="chat">
        <div class="flex-1 min-h-0">
          <ChatView
            :items="items" :tick="hive.transcriptTick[id]" :status="status" :since="st?.since" :tool="st?.tool" :detail="st?.detail"
            :bot="bot.id" :avatar="bot.profile.avatar" :color="bot.profile.color" :name="bot.profile.name" :live="alive" :suggestions="suggestions" :intro="intro"
            @open-diff="openDiff" @open-file="openFile" @terminal="openConsole" @suggest="s => composer?.set(s)" @wikilink="onWikilink"
          />
        </div>
        <div class="px-3 pb-2 pt-1">
          <div class="max-w-[820px] mx-auto">
            <div v-if="err" class="mb-2 text-bad text-[12px] font-mono whitespace-pre-wrap">{{ err }}</div>
            <LimitNotice :bot="id" />
            <div v-if="hive.stuck[id] && status === 'working'" class="mb-2 flex items-center gap-2 rounded-xl border border-warn/40 bg-warn/10 px-3 py-2 text-[12px]">
              <span class="flex-1">{{ bot.profile.name }} isn't responding to Stop. Claude Code may be stuck waiting on Anthropic (this happens near a usage limit).</span>
              <button class="btn !py-0.5 text-[12px]" title="Ends the session process. The conversation is kept: your next message resumes it." @click="hive.forceStop(id)">Force stop</button>
            </div>
            <Composer ref="composer" :bot="bot.id" :status="status" :running="alive" :model="bot.profile.model" :effort="bot.profile.effort" :chrome="bot.profile.chrome"
              :color="bot.profile.color" :placeholder="`Message ${bot.profile.name}…  (/ for commands)`" @send="send" @interrupt="interrupt" />
          </div>
        </div>
      </section>

      <!-- right panel -->
      <template v-if="panelOpen">
        <div class="w-1 cursor-col-resize hover:bg-accent/40 transition-colors" @mousedown.prevent="startDrag" />
        <aside class="shrink-0 border-l border-line flex flex-col bg-panel" data-zoom-zone="panel" :style="{ width: shownW + 'px' }">
          <div class="flex items-center gap-0.5 px-2 h-10 border-b border-line overflow-x-auto shrink-0">
            <button v-for="x in tabs" :key="x.id" class="shrink-0 flex items-center gap-1.5 px-2 py-1 rounded-md text-[12px] transition"
                    :class="tab === x.id ? 'bg-panel-2 text-fg' : 'text-muted hover:text-fg-2'" @click="tab = x.id">
              <Icon :name="x.icon" :size="13" /> <span v-if="panelW > 420 || tab === x.id">{{ x.label }}</span>
              <span v-if="x.id === 'terminal' && status === 'needs_you'" class="w-1.5 h-1.5 rounded-full bg-warn animate-pulse" />
            </button>
          </div>
          <div class="flex-1 min-h-0 relative">
            <div v-show="tab === 'terminal'" class="absolute inset-0">
              <TerminalPane :id="id" :alive="alive" :visible="tab === 'terminal'" @start="start(false)" />
            </div>
            <!-- console text scales via its font size; the other panels zoom as a whole (Ctrl/⌘ + / −) -->
            <div v-if="tab !== 'terminal'" class="h-full" style="zoom: var(--hv-panel-scale, 1)">
              <SessionsPanel v-if="tab === 'sessions'" :bot="id" @tab="x => (tab = x)" />
              <FilesPanel v-else-if="tab === 'files'" :bot="id" :root="cwd" :focus="fileFocus" @open-diff="openDiff" />
              <DiffPanel v-else-if="tab === 'diff'" :cwd="cwd" :visible="tab === 'diff'" :focus="diffFocus" :summary="lastSummary" @ask="send" @quote="t => composer?.append(t)" />
              <MemoryPanel v-else-if="tab === 'memory'" :bot="id" />
              <ReportsPanel v-else-if="tab === 'reports'" :bot="id" />
              <BotSchedules v-else-if="tab === 'schedules'" :bot="id" @use="s => composer?.set(s)" />
              <BrowserPanel v-else-if="tab === 'browser'" :bot="id" :chrome="bot.profile.chrome" />
            </div>
          </div>
        </aside>
      </template>
    </div>
    <BotEditor v-if="editing" :bot="bot" @close="editing = false" @saved="hive.refreshBots()" @deleted="hive.refreshBots(); router.push('/')" />
  </div>
</template>
