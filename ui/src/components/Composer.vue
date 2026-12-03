<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { api, type FolderInfo } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { useRoute } from 'vue-router'
import { loadDraft, saveDraft } from '@/lib/drafts'
import { modelShort } from '@/lib/format'
import { canSpeak, canSpeakIn, downloadModel, initVoice, isVoiceOn, preparePocket, setVoiceOn, speech, startRecording, stopRecording, stopSpeaking, voice } from '@/lib/voice'

const props = defineProps<{
  /** when set, the model / effort / folder chips are live controls for this bot */
  bot?: string
  status: string
  placeholder?: string
  model?: string | null
  effort?: string | null
  chrome?: boolean
  running?: boolean
  disabled?: boolean
  color?: string
  /** where the unsent draft is kept (defaults to this page + bot) */
  draftKey?: string
}>()
const emit = defineEmits<{ (e: 'send', text: string): void; (e: 'interrupt'): void }>()

const hive = useHive()
const b = computed(() => (props.bot ? hive.botById(props.bot) : undefined))
const model = computed(() => b.value?.profile.model ?? props.model)
const effort = computed(() => b.value?.profile.effort ?? props.effort)

// ── chip menus ──
const menu = ref<null | 'plus' | 'settings'>(null)
const view = ref<'main' | 'folder'>('main')
function openSettings(v: 'main' | 'folder' = 'main') { if (menu.value === 'settings' && view.value === v) { menu.value = null; return } view.value = v; confirmTo.value = undefined; menu.value = 'settings' }
const MODELS = [
  ['default', 'Default', 'Your Claude Code default'], ['opus', 'Opus', 'Most capable'], ['sonnet', 'Sonnet', 'Fast & capable'],
  ['haiku', 'Haiku', 'Fastest, cheapest'], ['fable', 'Fable', 'Frontier model'],
]
const LEVELS = ['low', 'medium', 'high', 'xhigh', 'max']
const modelLabel = computed(() => (MODELS.find(m => m[0] === (model.value || 'default'))?.[1] ?? modelShort(model.value!)) + (model.value && model.value !== 'default' ? '' : ''))
const level = computed(() => LEVELS.indexOf(effort.value ?? ''))
// on by default: only an explicit `notify: false` turns it off
const notifyOn = computed(() => b.value?.profile.notify !== false)
async function setProfile(patch: Record<string, any>, msg: string) {
  if (!props.bot) return
  try { await hive.saveProfile(props.bot, patch); note(msg) } catch (e) { note(String(e)) }
}
const flash = ref('')
function note(t: string) { flash.value = t; setTimeout(() => flash.value === t && (flash.value = ''), 3200) }
async function pickOption(key: 'model' | 'effort', v: string) {
  if (!props.bot) return
  try {
    await hive.setOption(props.bot, key, v)
    const live = !!hive.sessions[props.bot]?.alive
    note(!live ? 'Used when the session starts'
      : key === 'effort' && v === 'default' ? 'Applies from the next session'
      : hive.pending[props.bot]?.[key] ? 'Switches when the bot is idle' : `Sent /${key} ${v}`)
  } catch (e) { note(String(e)) }
}

// ── working folder ──
const folder = ref<FolderInfo | null>(null)
const ownFolder = computed(() => !!b.value && (!b.value.profile.cwd || b.value.resolved_cwd.replace(/\/$/, '') === b.value.dir.replace(/\/$/, '')))
const RECENT_KEY = 'hive.recentFolders'
const recent = ref<string[]>(JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]'))
const recentShown = computed(() => recent.value.filter(r => r !== b.value?.resolved_cwd).slice(0, 5))
watch(() => b.value?.resolved_cwd, async p => { folder.value = p ? await api.folderInfo(p).catch(() => null) : null }, { immediate: true })
const confirmTo = ref<string | null | undefined>(undefined) // pending folder change awaiting restart confirmation
async function chooseFolder() {
  const d = await open({ directory: true, multiple: false, defaultPath: b.value?.resolved_cwd })
  if (typeof d === 'string') await useFolder(d)
}
async function useFolder(path: string | null) {
  if (!props.bot) return
  if (path) {
    recent.value = [path, ...recent.value.filter(r => r !== path)].slice(0, 8)
    localStorage.setItem(RECENT_KEY, JSON.stringify(recent.value))
  }
  if (hive.sessions[props.bot]?.alive) { confirmTo.value = path; return }
  await hive.setFolder(props.bot, path, false)
  view.value = 'main'
  note('Next session opens in ' + (path ? path.split('/').pop() : 'its own folder'))
}
async function confirmSwitch(restart: boolean) {
  if (!props.bot || confirmTo.value === undefined) return
  const to = confirmTo.value
  confirmTo.value = undefined
  view.value = 'main'
  await hive.setFolder(props.bot, to, restart)
  note(restart ? 'Restarted in ' + (to ? to.split('/').pop() : 'its own folder') : 'Used from the next session')
}
// ── extra folders (Claude Code's additionalDirectories) ──
const addDirs = computed<string[]>(() => b.value?.profile.add_dirs ?? [])
const dirsPending = ref(false)
async function saveDirs(list: string[], msg: string) {
  if (!props.bot) return
  await hive.saveProfile(props.bot, { add_dirs: list })
  const live = !!hive.sessions[props.bot]?.alive
  dirsPending.value = live
  note(live ? msg + ' · from the next session' : msg)
}
async function addDir() {
  const d = await open({ directory: true, multiple: false, defaultPath: b.value?.resolved_cwd })
  if (typeof d !== 'string' || addDirs.value.includes(d) || d === b.value?.resolved_cwd) return
  await saveDirs([...addDirs.value, d], 'Added ' + d.split('/').pop())
}
const removeDir = (d: string) => saveDirs(addDirs.value.filter(x => x !== d), 'Removed ' + d.split('/').pop())
async function restartNow() {
  if (!props.bot || !b.value) return
  dirsPending.value = false
  await hive.setFolder(props.bot, b.value.profile.cwd ?? null, true)
  note('Restarted with the new folders')
}
const tilde = (p?: string | null) => (p ?? '').replace(/^\/Users\/[^/]+/, '~')
function onDocDown(e: MouseEvent) {
  if (menu.value && !(e.target as HTMLElement).closest('.chipmenu')) { menu.value = null; confirmTo.value = undefined }
}
onMounted(() => document.addEventListener('mousedown', onDocDown))
onUnmounted(() => document.removeEventListener('mousedown', onDocDown))

const text = ref('')
const ta = ref<HTMLTextAreaElement>()
/** files are copied into the vault's Files/; folders are referenced where they are */
const attachments = ref<{ path: string; dir: boolean }[]>([])
const sel = ref(0)
const dragging = ref(false)

// unsent text survives navigating away (and restarts)
const route = useRoute()
const draftKey = computed(() => props.draftKey ?? `${route.path}|${props.bot ?? ''}`)
watch(draftKey, (k, old) => {
  if (old) saveDraft(old, text.value, attachments.value)
  const d = loadDraft(k)
  text.value = d.text
  attachments.value = d.attachments
}, { immediate: true })
watch([text, attachments], () => saveDraft(draftKey.value, text.value, attachments.value), { deep: true })

const SLASH = [
  ['/compact', 'Summarise the conversation to free context'], ['/clear', 'Start a fresh conversation'],
  ['/model', 'Switch model'], ['/context', 'Show context usage'], ['/cost', 'Show session cost'],
  ['/memory', 'Edit memory files'], ['/review', 'Review a pull request'], ['/init', 'Write a CLAUDE.md for this repo'],
  ['/loop', 'Run a prompt on an interval'], ['/schedule', 'Create a cloud scheduled task'], ['/agents', 'Manage subagents'],
  ['/mcp', 'Manage MCP servers'], ['/permissions', 'Edit tool permissions'], ['/resume', 'Resume a past session'],
]
const suggestions = computed(() => {
  const t = text.value
  if (!t.startsWith('/') || t.includes(' ') || t.includes('\n')) return []
  return SLASH.filter(([c]) => c.startsWith(t.toLowerCase())).slice(0, 7)
})
watch(suggestions, () => (sel.value = 0))

const working = computed(() => props.status === 'working' || props.status === 'starting')
const needsYou = computed(() => props.status === 'needs_you')

function autosize() {
  const el = ta.value
  if (!el) return
  el.style.height = 'auto'
  el.style.height = Math.min(el.scrollHeight, 260) + 'px'
}
watch(text, () => nextTick(autosize))

function submit() {
  const body = [text.value.trim(), ...attachments.value.map(a => `@${a.path}`)].filter(Boolean).join('\n')
  if (!body || props.disabled) return
  emit('send', body)
  text.value = ''
  attachments.value = []
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && listening.value) { finishListening(true); e.preventDefault(); return }
  if (suggestions.value.length) {
    if (e.key === 'ArrowDown') { sel.value = (sel.value + 1) % suggestions.value.length; e.preventDefault(); return }
    if (e.key === 'ArrowUp') { sel.value = (sel.value - 1 + suggestions.value.length) % suggestions.value.length; e.preventDefault(); return }
    if (e.key === 'Tab') { text.value = suggestions.value[sel.value][0] + ' '; e.preventDefault(); return }
  }
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); submit() }
  if (e.key === 'Escape' && working.value) emit('interrupt')
  else if (e.key === 'Escape' && voice.speaking) stopSpeaking()
}

async function attach() {
  menu.value = null
  const picked = await open({ multiple: true, directory: false })
  if (!picked) return
  const paths = Array.isArray(picked) ? picked : [picked]
  const copied = await api.importFiles(paths as string[])
  attachments.value.push(...copied.map(path => ({ path, dir: false })))
}
async function attachFolder() {
  menu.value = null
  const d = await open({ directory: true, multiple: false, defaultPath: b.value?.resolved_cwd })
  if (typeof d === 'string') attachments.value.push({ path: d, dir: true })
}

async function onDrop(e: DragEvent) {
  dragging.value = false
  // Tauri delivers native paths via its own drag-drop event; plain text drops are inserted.
  const t = e.dataTransfer?.getData('text/plain')
  if (t) text.value += t
}

// ── voice: 🎙 records and transcribes on this Mac; 🔊 reads replies aloud (and then spoken messages send themselves) ──
const owner = computed(() => props.bot ?? 'composer')
const listening = computed(() => voice.recording === owner.value)
const voiceOn = computed(() => !!props.bot && isVoiceOn(props.bot))
const micPanel = ref(false)
/** first use of 🔊: the one-time voice download, with progress */
const voicePanel = ref(false)
/** macOS (or Windows) is blocking the mic: help the user allow it */
const blockedPanel = ref(false)
onMounted(() => { initVoice() })
async function mic() {
  if (voice.transcribing) return
  if (listening.value) return finishListening()
  if (!voice.ready) { micPanel.value = !micPanel.value; return }
  blockedPanel.value = false
  await startRecording(owner.value)
  if (voice.error) { if (/microphone/i.test(voice.error)) blockedPanel.value = true; else note(voice.error) }
}
async function finishListening(cancel = false) {
  const hints = ['GhostTeam', 'Orchestrator', 'Claude Code', 'bot', ...hive.bots.map(x => x.profile.name), ...hive.teams.map(t => t.name)].join(', ')
  const said = (await stopRecording(cancel, hints)).trim()
  if (voice.error) { note(voice.error); return }
  if (cancel) return
  if (voice.micBlocked) { blockedPanel.value = true; return }
  if (!said) { note("Didn't catch that. Try again a little closer to the mic."); return }
  text.value = text.value.trim() ? `${text.value.trim()} ${said}` : said
  // in a voice conversation a spoken message goes straight out; otherwise it waits in the box to be checked
  if (voiceOn.value) submit()
  else nextTick(() => ta.value?.focus())
}
async function toggleVoice() {
  if (!props.bot) return
  const on = !voiceOn.value
  setVoiceOn(props.bot, on)
  if (!on) return note('Voice replies off')
  if (!canSpeakIn(voice.lang)) {
    // first use: fetch the voice (once), like the mic does for speech-to-text
    voicePanel.value = true
    await preparePocket(voice.lang)
    voicePanel.value = false
    if (speech.error) return note(speech.error)
  }
  note('Replies will be read aloud, with short updates while it works')
}
onUnmounted(() => { if (listening.value) stopRecording(true) })

defineExpose({ focus: () => ta.value?.focus(), set: (t: string) => { text.value = t; nextTick(() => ta.value?.focus()) },
  /** adds to what's already typed, cursor at the end */
  append: (t: string) => {
    text.value = text.value.trim() ? `${text.value.replace(/\s+$/, '')}\n\n${t}` : t
    nextTick(() => { const el = ta.value; if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length); el.scrollTop = el.scrollHeight } })
  }, attach: (p: string[]) => attachments.value.push(...p.map(path => ({ path, dir: false }))) })
</script>

<template>
  <div class="relative">
    <!-- slash command menu -->
    <Transition name="pop">
      <div v-if="suggestions.length" class="absolute bottom-full mb-2 left-0 w-80 card glass p-1 z-20">
        <button
          v-for="([c, d], i) in suggestions" :key="c"
          class="w-full flex items-baseline gap-2 px-2.5 py-1.5 rounded-lg text-left"
          :class="i === sel ? 'bg-panel-2' : ''"
          @mousedown.prevent="text = c + ' '"
        >
          <span class="font-mono text-[12px] text-accent">{{ c }}</span>
          <span class="text-[11.5px] text-muted truncate">{{ d }}</span>
        </button>
      </div>
    </Transition>

    <div
      class="hv-glow is-soft rounded-[22px]"
      :class="{ 'is-on': working || needsYou, 'is-amber': needsYou }"
      @dragover.prevent="dragging = true" @dragleave="dragging = false" @drop.prevent="onDrop"
    >
      <div class="box relative z-[2] rounded-[22px] border border-line glass" :class="dragging ? 'ring-2 ring-accent' : ''">
        <div v-if="attachments.length" class="flex flex-wrap gap-1.5 px-3 pt-2.5">
          <span v-for="(a, i) in attachments" :key="a.path" class="chip" :title="a.path">
            {{ a.dir ? '📁' : '📎' }} {{ a.path.split('/').filter(Boolean).pop() }}
            <button class="text-muted hover:text-fg" @click="attachments.splice(i, 1)">✕</button>
          </span>
        </div>
        <div class="flex items-end gap-1.5 p-1.5">
          <!-- + : files / folder -->
          <div class="chipmenu relative shrink-0">
            <button class="round plus" :class="{ open: menu === 'plus' }" title="Add files or a folder" @click="menu = menu === 'plus' ? null : 'plus'">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
            </button>
            <Transition name="pop">
              <div v-if="menu === 'plus'" class="absolute bottom-full mb-2 left-0 w-64 card !bg-panel shadow-2xl p-1 z-30">
                <button class="mitem" @click="attach"><span class="ic">📄</span><span class="flex-1">Files…</span><span class="text-muted text-[11px]">copied to Files/</span></button>
                <button class="mitem" @click="attachFolder"><span class="ic">📁</span><span class="flex-1">Folder…</span><span class="text-muted text-[11px]">referenced in place</span></button>
              </div>
            </Transition>
          </div>

          <textarea
            ref="ta" v-model="text" rows="1"
            class="flex-1 min-w-0 block resize-none bg-transparent px-1.5 outline-none placeholder:text-muted"
            style="font-size: calc(13.5px * var(--hv-text-scale, 1)); line-height: 20px; padding-top: 6px; padding-bottom: 6px; min-height: 32px"
            :placeholder="placeholder ?? 'Message…'"
            :disabled="disabled"
            @keydown="onKey"
          />

          <!-- settings: model, effort, folder, notifications… -->
          <div v-if="bot && b" class="chipmenu relative shrink-0">
            <button class="pill" :class="{ open: menu === 'settings' }" title="Model, effort, folder and more" @click="openSettings('main')">
              {{ modelLabel }}
              <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" class="opacity-60"><path d="M6 9l6 6 6-6" /></svg>
            </button>
            <Transition name="pop">
              <div v-if="menu === 'settings'" class="absolute bottom-full mb-2 right-0 w-[300px] card !bg-panel shadow-2xl z-30 text-[12.5px] overflow-hidden">
                <template v-if="view === 'main'">
                  <div class="p-1.5">
                    <div class="sec">Model</div>
                    <button v-for="[id, label, hint] in MODELS" :key="id" class="mitem" @click="pickOption('model', id)">
                      <span class="w-16 text-fg">{{ label }}</span><span class="text-muted text-[11px] flex-1">{{ hint }}</span>
                      <span class="radio" :class="{ on: (model || 'default') === id }" />
                    </button>
                  </div>
                  <div class="px-3 pb-3 pt-1 border-t border-line">
                    <div class="flex items-baseline gap-2 pt-2">
                      <span class="sec !p-0">Effort</span>
                      <span class="text-fg text-[12.5px] font-medium">{{ level >= 0 ? LEVELS[level] : 'Default' }}</span>
                      <div class="flex-1" />
                      <button v-if="level >= 0" class="text-[11px] text-muted hover:text-fg" @click="pickOption('effort', 'default')">Use default</button>
                    </div>
                    <div class="track mt-2">
                      <button v-for="(l, i) in LEVELS" :key="l" class="stop" :class="{ on: i <= level, cur: i === level }" :title="l" @click="pickOption('effort', l)" />
                    </div>
                    <div class="flex justify-between text-[10.5px] text-muted mt-1"><span>Faster</span><span>Smarter</span></div>
                  </div>
                  <div class="p-1.5 border-t border-line">
                    <button class="mitem" @click="openSettings('folder')">
                      <span class="ic">{{ ownFolder ? '🏠' : '📁' }}</span>
                      <span class="flex-1 min-w-0">
                        <span class="block text-fg">Working folder</span>
                        <span class="block text-muted text-[11px] truncate font-mono">{{ ownFolder ? 'Bot folder' : tilde(b.resolved_cwd) }}</span>
                      </span>
                      <span class="text-muted">›</span>
                    </button>
                    <button class="mitem" @click="setProfile({ notify: !notifyOn }, notifyOn ? 'Notifications off for this bot' : 'Notifications on')">
                      <span class="ic">🔔</span>
                      <span class="flex-1 min-w-0">
                        <span class="block text-fg">Notify me</span>
                        <span class="block text-muted text-[11px]">When it finishes or needs you</span>
                      </span>
                      <span class="switch" :class="{ on: notifyOn }" />
                    </button>
                    <button class="mitem" @click="setProfile({ chrome: !b.profile.chrome }, 'Chrome ' + (b.profile.chrome ? 'off' : 'on') + ' from the next session')">
                      <span class="ic">🌐</span>
                      <span class="flex-1 min-w-0">
                        <span class="block text-fg">Chrome</span>
                        <span class="block text-muted text-[11px]">Claude in Chrome · from next session</span>
                      </span>
                      <span class="switch" :class="{ on: b.profile.chrome }" />
                    </button>
                  </div>
                </template>

                <!-- working folder -->
                <div v-else class="p-3">
                  <template v-if="confirmTo === undefined">
                    <button class="text-[11.5px] text-muted hover:text-fg mb-2" @click="view = 'main'">‹ Back</button>
                    <div class="sec !p-0 mb-1">Working folder <span class="normal-case font-normal tracking-normal">· Claude Code runs here</span></div>
                    <div class="font-mono text-[11.5px] text-fg-2 break-all">{{ tilde(b.resolved_cwd) }}</div>
                    <div class="flex flex-wrap gap-1.5 mt-2">
                      <span v-if="folder?.git_branch" class="chip !text-[11px]">⎇ {{ folder.git_branch }}</span>
                      <span v-if="folder?.has_dot_claude" class="chip !text-[11px]">⚙︎ .claude/</span>
                      <span v-if="ownFolder" class="chip !text-[11px]">🏠 bot's vault folder</span>
                    </div>
                    <div v-if="folder?.claude_md.length" class="mt-2.5 space-y-0.5">
                      <div class="text-muted text-[11px]">Claude Code will load:</div>
                      <div v-for="c in folder.claude_md" :key="c" class="font-mono text-[11px] text-ok truncate" :title="c">✓ {{ tilde(c) }}</div>
                    </div>
                    <div v-else-if="!ownFolder" class="mt-2.5 text-[11px] text-muted">No CLAUDE.md here. Run <span class="font-mono text-accent">/init</span> in the session to create one.</div>

                    <!-- other folders the bot can use -->
                    <div class="border-t border-line my-2.5" />
                    <div class="sec !p-0 mb-1">Also available</div>
                    <div v-if="!ownFolder" class="dir">
                      <span class="ic">🏠</span>
                      <span class="flex-1 min-w-0">
                        <span class="block text-fg text-[12px]">Bot folder <span class="text-muted">· memory & reports</span></span>
                        <span class="block font-mono text-[10.5px] text-muted truncate" :title="b.dir">{{ tilde(b.dir) }}</span>
                      </span>
                      <span class="text-[10.5px] text-muted">always</span>
                    </div>
                    <div v-for="d in addDirs" :key="d" class="dir">
                      <span class="ic">📁</span>
                      <span class="flex-1 min-w-0">
                        <span class="block text-fg text-[12px] truncate">{{ d.split('/').filter(Boolean).pop() }}</span>
                        <span class="block font-mono text-[10.5px] text-muted truncate" :title="d">{{ tilde(d) }}</span>
                      </span>
                      <button class="x" title="Remove" @click="removeDir(d)">✕</button>
                    </div>
                    <button class="mitem" @click="addDir"><span class="ic">＋</span> Add a folder…</button>
                    <div v-if="dirsPending" class="mt-1 px-2 text-[11px] text-muted">
                      Used from the next session · <button class="text-accent hover:underline" @click="restartNow">Restart now</button>
                    </div>

                    <div class="border-t border-line my-2.5" />
                    <div class="sec !p-0 mb-1">Change working folder</div>
                    <button class="mitem" @click="chooseFolder">📂 Choose folder…</button>
                    <button v-for="r in recentShown" :key="r" class="mitem" :title="r" @click="useFolder(r)">
                      <span class="text-muted">↺</span> <span class="truncate font-mono text-[11.5px]">{{ tilde(r) }}</span>
                    </button>
                    <button v-if="!ownFolder" class="mitem" @click="useFolder(null)">🏠 Back to the bot's own folder</button>
                  </template>
                  <template v-else>
                    <div class="font-medium text-[13px] mb-1">Restart {{ b.profile.name }} in {{ confirmTo ? confirmTo.split('/').pop() : 'its own folder' }}?</div>
                    <div class="text-muted text-[11.5px] leading-relaxed">Claude Code reads a folder's CLAUDE.md and settings when a session starts, so this begins a fresh session there. The current conversation stays in history.</div>
                    <div class="flex gap-2 mt-3">
                      <button class="btn btn-primary !py-1" @click="confirmSwitch(true)">Restart there</button>
                      <button class="btn !py-1" @click="confirmSwitch(false)">Next session</button>
                      <div class="flex-1" />
                      <button class="btn btn-ghost !py-1" @click="confirmTo = undefined">Cancel</button>
                    </div>
                  </template>
                </div>
              </div>
            </Transition>
          </div>
          <span v-else-if="model" class="pill !cursor-default">{{ modelShort(model) }}</span>

          <!-- voice -->
          <div v-if="bot && canSpeak && speech.available" class="relative">
          <Transition name="pop">
            <div v-if="voicePanel" class="absolute bottom-full right-0 mb-2 w-72 card glass p-3.5 z-30 text-[12px]">
              <div class="font-medium text-[13px]">Getting the bot voice ready</div>
              <div class="text-muted mt-1 leading-relaxed">A one-time download. The voice then runs on this computer, offline, and costs no Claude tokens.</div>
              <div class="mt-3 h-1.5 rounded-full bg-panel-2 overflow-hidden">
                <div class="h-full bg-accent transition-all" :style="{ width: (speech.installing ? 3 : speech.total ? Math.max(3, 100 * speech.got / speech.total) : 3) + '%' }" />
              </div>
              <div class="mt-1 text-muted tabular-nums">
                {{ speech.installing ? 'Downloading Pocket TTS (8 MB)…' : speech.got ? `Voice model: ${Math.round(speech.got / 1e6)} of ~${Math.round(speech.total / 1e6)} MB` : 'Starting…' }}
              </div>
            </div>
          </Transition>
          <button class="round voice-btn" :class="{ on: voiceOn, talking: voice.speaking && voiceOn }"
                  :title="voiceOn ? (voice.speaking ? 'Speaking… click to turn voice replies off' : 'Voice replies on: click to turn off') : 'Read replies aloud'"
                  @click="voice.speaking && voiceOn ? stopSpeaking() : toggleVoice()">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M11 5 6 9H3v6h3l5 4V5z" />
              <template v-if="voiceOn"><path d="M15.5 8.5a5 5 0 0 1 0 7" /><path d="M18.5 5.5a9 9 0 0 1 0 13" /></template>
              <path v-else d="m16 9 5 6m0-6-5 6" />
            </svg>
          </button>
          </div>
          <div class="relative">
            <button class="round mic-btn" :class="{ rec: listening, busy: voice.transcribing && !listening }" :disabled="voice.transcribing"
                    :style="listening ? { boxShadow: `0 0 0 ${3 + voice.level * 9}px color-mix(in srgb, #e06c75 ${22 + voice.level * 30}%, transparent)` } : undefined"
                    :title="listening ? 'Stop and transcribe (Esc cancels)' : voice.transcribing ? 'Transcribing…' : 'Speak your message'" @click="mic">
              <span v-if="voice.transcribing && !listening" class="w-3.5 h-3.5 rounded-full border-2 border-current border-t-transparent animate-spin" />
              <span v-else-if="listening" class="inline-block w-2.5 h-2.5 rounded-[3px] bg-current" />
              <svg v-else width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
              </svg>
            </button>
            <!-- first use: the one-time speech model download -->
            <Transition name="pop">
              <div v-if="micPanel && !voice.ready" class="absolute bottom-full right-0 mb-2 w-72 card glass p-3.5 z-30 text-[12px]">
                <div class="font-medium text-[13px]">Talk to your bots</div>
                <div class="text-muted mt-1 leading-relaxed">Voice needs a speech model (190 MB, downloaded once). It runs on this Mac: nothing you say leaves it.</div>
                <div v-if="voice.downloading" class="mt-3">
                  <div class="h-1.5 rounded-full bg-panel-2 overflow-hidden"><div class="h-full bg-accent transition-all" :style="{ width: (voice.total ? (voice.downloaded / voice.total) * 100 : 0) + '%' }" /></div>
                  <div class="mt-1 text-muted tabular-nums">{{ Math.round(voice.downloaded / 1e6) }} / {{ Math.round(voice.total / 1e6) }} MB</div>
                </div>
                <div v-if="voice.error" class="mt-2 text-bad">{{ voice.error }}</div>
                <div class="mt-3 flex justify-end gap-2">
                  <button class="btn btn-ghost !py-1" @click="micPanel = false">Not now</button>
                  <button class="btn btn-primary !py-1" :disabled="voice.downloading" @click="downloadModel().then(() => { if (voice.ready) { micPanel = false; mic() } })">{{ voice.downloading ? 'Downloading…' : 'Download' }}</button>
                </div>
              </div>
            </Transition>
            <!-- the OS is blocking the mic (common for apps that aren't signed yet) -->
            <Transition name="pop">
              <div v-if="blockedPanel" class="absolute bottom-full right-0 mb-2 w-72 card glass p-3.5 z-30 text-[12px]">
                <div class="font-medium text-[13px]">GhostTeam can't hear your mic</div>
                <div class="text-muted mt-1 leading-relaxed">
                  {{ hive.platform === 'windows' ? 'Windows' : 'macOS' }} is blocking microphone access. Open the settings, turn on <span class="text-fg">GhostTeam</span>, then try the mic again.
                  <template v-if="hive.platform === 'macos'"> If it isn't in the list, press the mic once more so macOS asks.</template>
                </div>
                <div v-if="voice.error" class="mt-2 text-bad">{{ voice.error }}</div>
                <div class="mt-3 flex justify-end gap-2">
                  <button class="btn btn-ghost !py-1" @click="blockedPanel = false">Close</button>
                  <button v-if="hive.platform !== 'linux'" class="btn btn-primary !py-1" @click="api.openMicSettings(); blockedPanel = false">Open microphone settings</button>
                </div>
              </div>
            </Transition>
          </div>

          <button v-if="working" class="round stop-btn" title="Interrupt (Esc)" @click="emit('interrupt')">
            <span class="inline-block w-2.5 h-2.5 rounded-[3px] bg-current" />
          </button>
          <button
            class="round send text-white"
            :disabled="!text.trim() && !attachments.length"
            :style="{ background: `linear-gradient(135deg, ${color || '#c678dd'}, #61afef)` }"
            title="Send (Enter)"
            @click="submit"
          >
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M5 12l7-7 7 7" /></svg>
          </button>
        </div>
      </div>
    </div>

    <!-- quiet context line under the box -->
    <div v-if="bot && b" class="flex items-center gap-3 px-3.5 pt-1.5 h-6 text-[11px] text-muted min-w-0">
      <span v-if="folder?.git_branch" class="shrink-0">⎇ {{ folder.git_branch }}</span>
      <button class="ctx min-w-0" :title="b.resolved_cwd" @click="openSettings('folder')">
        <span>{{ ownFolder ? '🏠' : '📁' }}</span>
        <span class="truncate">{{ ownFolder ? 'Bot folder' : folder?.name ?? '…' }}</span>
        <span v-if="!ownFolder && folder?.claude_md.length" class="w-1.5 h-1.5 rounded-full bg-ok shrink-0" title="CLAUDE.md found" />
      </button>
      <button v-if="addDirs.length || !ownFolder" class="ctx shrink-0" :title="[!ownFolder ? b.dir : '', ...addDirs].filter(Boolean).join('\n')" @click="openSettings('folder')">
        +{{ addDirs.length + (ownFolder ? 0 : 1) }} folder{{ addDirs.length + (ownFolder ? 0 : 1) > 1 ? 's' : '' }}
      </button>
      <span v-if="b.profile.chrome" class="shrink-0">🌐 Chrome</span>
      <span v-if="!notifyOn" class="shrink-0" title="Notifications are off for this bot">🔕</span>
      <div class="flex-1" />
      <Transition name="pop" mode="out-in">
        <span v-if="flash" :key="flash" class="text-accent truncate min-w-0">{{ flash }}</span>
        <span v-else-if="!running" class="truncate min-w-0">Sending starts the session</span>
        <span v-else-if="effort" class="truncate min-w-0">effort {{ effort }}</span>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.box { transition: border-color .2s, box-shadow .2s; }
/* focus: a soft accent ring around the whole box */
.box:focus-within { border-color: color-mix(in srgb, var(--hv-accent) 28%, var(--hv-line-2)); box-shadow: 0 0 0 2px color-mix(in srgb, var(--hv-accent) 7%, transparent); }
.voice-btn, .mic-btn { color: var(--hv-muted); }
.voice-btn:hover, .mic-btn:hover { color: var(--hv-fg); background: var(--hv-panel-2); }
.voice-btn.on { color: var(--hv-accent); }
.voice-btn.talking svg { animation: hv-breathe 1.2s ease-in-out infinite; }
.mic-btn.rec { color: #fff; background: #e06c75; transition: box-shadow .08s linear; }
.mic-btn.busy { color: var(--hv-accent); }
.round { width: 32px; height: 32px; flex: none; border-radius: 999px; display: grid; place-items: center; transition: transform .12s, background .15s, color .15s, border-color .15s; }
.plus { border: 1px solid var(--hv-line-2); color: var(--hv-fg-2); }
.plus:hover, .plus.open { color: var(--hv-fg); background: var(--hv-panel-2); }
.plus.open svg { transform: rotate(45deg); }
.plus svg { transition: transform .2s; }
.stop-btn { border: 1px solid var(--hv-line-2); color: var(--hv-fg); }
.stop-btn:hover { background: var(--hv-panel-2); }
.pill { height: 32px; display: inline-flex; align-items: center; gap: 5px; padding: 0 11px; border-radius: 999px; font-size: 12.5px; color: var(--hv-fg-2); white-space: nowrap; transition: background .15s, color .15s; cursor: pointer; }
.pill:hover, .pill.open { background: var(--hv-panel-2); color: var(--hv-fg); }
.ctx { display: inline-flex; align-items: center; gap: 5px; border-radius: 6px; padding: 1px 4px; margin: 0 -4px; }
.ctx:hover { color: var(--hv-fg); background: var(--hv-panel-2); }
.sec { font-size: 10.5px; font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: var(--hv-muted); padding: 6px 8px 4px; }
.mitem { width: 100%; display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-radius: 8px; text-align: left; font-size: 12.5px; color: var(--hv-fg-2); min-width: 0; }
.mitem:hover { background: var(--hv-panel-2); color: var(--hv-fg); }
.dir { display: flex; align-items: center; gap: 8px; padding: 5px 8px; border-radius: 8px; }
.dir:hover { background: var(--hv-panel-2); }
.x { color: var(--hv-muted); font-size: 11px; padding: 2px 4px; border-radius: 4px; opacity: 0; }
.dir:hover .x { opacity: 1; }
.x:hover { color: var(--color-bad); }
.ic { width: 18px; text-align: center; flex: none; }
.radio { width: 14px; height: 14px; border-radius: 999px; border: 1.5px solid var(--hv-line-2); flex: none; transition: border-color .15s, box-shadow .15s; }
.radio.on { border-color: var(--hv-accent); box-shadow: inset 0 0 0 3px var(--hv-panel), inset 0 0 0 8px var(--hv-accent); }
.switch { width: 28px; height: 16px; border-radius: 999px; background: var(--hv-line-2); position: relative; flex: none; transition: background .2s; }
.switch::after { content: ''; position: absolute; top: 2px; left: 2px; width: 12px; height: 12px; border-radius: 999px; background: white; transition: transform .2s; }
.switch.on { background: var(--hv-accent); }
.switch.on::after { transform: translateX(12px); }
.track { display: grid; grid-template-columns: repeat(5, 1fr); gap: 4px; }
.stop { height: 8px; border-radius: 999px; background: var(--hv-panel-2); border: 1px solid var(--hv-line); transition: background .15s, transform .12s; }
.stop:hover { transform: scaleY(1.4); }
.stop.on { background: color-mix(in srgb, var(--hv-accent) 55%, var(--hv-panel-2)); border-color: transparent; }
.stop.cur { background: var(--hv-accent); }
.send:disabled { opacity: .35; filter: grayscale(.6); }
.send:not(:disabled):hover { transform: scale(1.06); box-shadow: 0 6px 20px -6px #c678dd; }
.pop-enter-active, .pop-leave-active { transition: opacity .15s, transform .15s; }
.pop-enter-from, .pop-leave-to { opacity: 0; transform: translateY(4px); }
</style>
