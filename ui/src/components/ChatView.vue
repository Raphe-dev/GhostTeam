<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { Item } from '@/lib/transcript'
import BotAvatar from './BotAvatar.vue'
import MarkdownView from './MarkdownView.vue'
import ToolCard from './ToolCard.vue'
import ThinkingIndicator from './ThinkingIndicator.vue'
import { liveOf } from '@/stores/terminals'
import { sameStart, type Live } from '@/lib/live'
import PromptCard from './PromptCard.vue'
import InlineTerminal from './InlineTerminal.vue'
import { useHive } from '@/stores/hive'
import { modelShort } from '@/lib/format'
import ApprovalCard from './ApprovalCard.vue'
import BotProposals from './BotProposals.vue'

const props = defineProps<{
  items: Item[]
  tick?: number
  status?: string
  since?: number
  tool?: string | null
  detail?: string | null
  bot?: string
  avatar?: string
  color?: string
  name?: string
  live?: boolean
  suggestions?: string[]
  /** a greeting shown as the bot's first message of a conversation (the Orchestrator's intro) */
  intro?: string
}>()
const emit = defineEmits<{
  (e: 'open-diff', file: string): void
  (e: 'open-file', file: string): void
  (e: 'terminal'): void
  (e: 'suggest', text: string): void
  (e: 'wikilink', t: string): void
}>()

const hive = useHive()
const scroller = ref<HTMLElement>()
const now = ref(Date.now())
let clock = 0
onMounted(() => { clock = window.setInterval(() => (now.value = Date.now()), 1000) })
onUnmounted(() => clearInterval(clock))

// questions & permission requests answered right here
const prompts = computed(() => (props.bot ? hive.prompts[props.bot] ?? [] : []))
// anything else Claude Code is waiting on (folder trust, unknown dialogs) → the live terminal inline
const inlineTerm = computed(() => !!props.bot && !!props.live && !prompts.value.length && props.status === 'needs_you')
// only if it's still waiting after a moment: brief "needs you" blips never flash a terminal
const showInline = ref(false)
let inlineT = 0
watch(inlineTerm, v => {
  clearTimeout(inlineT)
  if (v) inlineT = window.setTimeout(() => (showInline.value = inlineTerm.value), 1500)
  else showInline.value = false
}, { immediate: true })

// your message appears instantly; it's replaced by the real one once Claude Code records it
const norm = (t: string) => t.replace(/\s+/g, ' ').trim().slice(0, 60)
const outbox = computed(() => {
  void props.tick
  const list = props.bot ? hive.outbox[props.bot] ?? [] : []
  const seen = new Set(props.items.filter(i => i.kind === 'user').slice(-20).map(i => norm((i as any).text)))
  return list.filter(o => !seen.has(norm(o.text)))
})
// Claude Code confirms a prompt through the UserPromptSubmit hook
const acked = (ts: number) => !!props.bot && (hive.hookEvents[props.bot] ?? []).some(e => e.event === 'UserPromptSubmit' && e.ts >= ts - 2000)
watch(outbox, (o, _, ) => {
  if (props.bot && hive.outbox[props.bot] && o.length < hive.outbox[props.bot].length) hive.outbox[props.bot] = [...o]
})
const limit = ref(250)
const stick = ref(true)
const openThinking = ref<Record<string, boolean>>({})

const visible = computed(() => {
  void props.tick
  return props.items.slice(-limit.value)
})
// bot output is grouped per turn: the avatar shows once, on the first message after yours
const runStart = computed(() => {
  const s = new Set<string>()
  let said = false
  for (const it of visible.value) {
    if (it.kind === 'user') { said = false; continue }
    if (it.kind === 'text' && !said) { s.add(it.id); said = true }
  }
  return s
})
// the live indicator joins the current turn rather than starting a new block
const turnOpen = computed(() => { const l = visible.value[visible.value.length - 1]; return !!l && l.kind !== 'user' && l.kind !== 'system' })
const hidden = computed(() => Math.max(0, props.items.length - limit.value))
const working = computed(() => (props.status === 'working' || props.status === 'starting') && !prompts.value.length)
const needsYou = computed(() => props.status === 'needs_you')

// ── the reply as it's being written ──
// Claude Code saves a message to its transcript only once it's complete, but it draws it on screen as it
// streams. While the bot works we read that screen and show the text, until the saved message lands.
const stream = ref<Live | null>(null)
let liveTimer = 0
function pollLive() {
  const l = props.bot ? liveOf(props.bot) : null
  if (l?.text) {
    // already in the chat? (the transcript caught up)
    const said: string[] = []
    for (let i = visible.value.length - 1; i >= 0; i--) {
      const it: any = visible.value[i]
      if (it.kind === 'user') break
      if (it.kind === 'text') said.push(it.text)
    }
    if (said.some(t => sameStart(l.text!, t))) { l.text = null; caughtUp = true }
  }
  const prev = stream.value
  // Claude Code redraws (and blinks) parts of its screen: a reply that vanishes for a moment stays shown
  // for a beat instead of flickering. Text that the transcript caught up with clears at once (above).
  const now = Date.now()
  if (l?.text) lastLiveAt = now
  else if (l && prev?.text && !caughtUp && now - lastLiveAt < 1200) l.text = prev.text
  caughtUp = false
  if (prev?.text !== l?.text || prev?.verb !== l?.verb || prev?.tokens !== l?.tokens) stream.value = l
}
let lastLiveAt = 0
let caughtUp = false
watch(working, w => {
  clearInterval(liveTimer)
  stream.value = null
  if (w) { pollLive(); liveTimer = window.setInterval(pollLive, 250) }
}, { immediate: true })
onUnmounted(() => clearInterval(liveTimer))
const liveText = computed(() => (working.value ? stream.value?.text ?? null : null))
// what this bot proposed and is waiting on you for (the Orchestrator's start/create/message requests)
const proposals = computed(() => (props.bot ? hive.pendingApprovals.filter(a => a.from === props.bot) : []))
const newBots = computed(() => proposals.value.filter(a => a.kind === 'create_bot'))
const otherProposals = computed(() => proposals.value.filter(a => a.kind !== 'create_bot'))
const lastId = computed(() => visible.value[visible.value.length - 1]?.id)

function onScroll() {
  const el = scroller.value
  if (!el) return
  stick.value = el.scrollHeight - el.scrollTop - el.clientHeight < 120
}
function toBottom(smooth = false) {
  const el = scroller.value
  if (el) el.scrollTo({ top: el.scrollHeight, behavior: smooth ? 'smooth' : 'auto' })
}
watch(() => [props.tick, props.items.length, props.status, prompts.value.length, outbox.value.length, proposals.value.length], () => { if (stick.value) nextTick(() => toBottom(true)) })
onMounted(() => nextTick(() => toBottom()))
defineExpose({ toBottom })
</script>

<template>
  <div ref="scroller" class="h-full overflow-y-auto" @scroll="onScroll">
    <div class="max-w-[820px] mx-auto px-6 pt-6 pb-10 space-y-3" style="zoom: var(--hv-text-scale, 1)">
      <!-- the bot's greeting opens every conversation (only while the chat is shown from its start) -->
      <template v-if="intro && !hidden">
        <div v-if="!items.length && !outbox.length" class="pt-10 pb-4 grid place-items-center hv-enter">
          <BotAvatar :bot="bot" :name="name" :color="color" :size="96" :status="live ? 'idle' : hive.shownStatus(bot ?? '')" :halo="false" />
        </div>
        <div class="flex gap-3 hv-enter">
          <BotAvatar :bot="bot" :name="name" :color="color" :size="28" still class="-mt-0.5" />
          <div class="min-w-0 flex-1"><MarkdownView :source="intro" @wikilink="t => emit('wikilink', t)" /></div>
        </div>
        <div v-if="!items.length && !outbox.length && suggestions?.length" class="pl-10 flex flex-wrap gap-2 hv-enter">
          <button v-for="s in suggestions" :key="s" class="btn text-[12.5px]" @click="emit('suggest', s)">{{ s }}</button>
        </div>
      </template>

      <!-- empty state -->
      <div v-else-if="!items.length && !working && !outbox.length && !prompts.length" class="pt-16 pb-6 text-center hv-enter">
        <div class="inline-block">
          <BotAvatar :bot="bot" :name="name" :color="color" :size="120" :status="live ? 'idle' : hive.shownStatus(bot ?? '')" :halo="false" />
        </div>
        <div class="mt-5 text-lg font-semibold">Talk to {{ name }}</div>
        <div class="text-muted mt-1 text-[13px]">Messages go straight into a real Claude Code session. The terminal tab shows the same session.</div>
        <div v-if="suggestions?.length" class="mt-6 flex flex-wrap justify-center gap-2">
          <button v-for="s in suggestions" :key="s" class="btn" @click="emit('suggest', s)">{{ s }}</button>
        </div>
      </div>

      <button v-if="hidden" class="mx-auto block btn btn-ghost text-[12px]" @click="limit += 250">Show {{ Math.min(hidden, 250) }} earlier…</button>

      <template v-for="it in visible" :key="it.id">
        <!-- user -->
        <div v-if="it.kind === 'user'" class="flex justify-end hv-enter">
          <div class="max-w-[80%] rounded-2xl rounded-br-md px-4 py-2.5 text-[13.5px] whitespace-pre-wrap selectable border border-line"
               :style="{ background: `color-mix(in srgb, ${color || '#c678dd'} 14%, var(--hv-panel))` }">
            {{ it.text }}
            <div v-if="it.images" class="text-[11px] text-muted mt-1">🖼 {{ it.images }} image{{ it.images > 1 ? 's' : '' }}</div>
          </div>
        </div>

        <!-- slash command -->
        <div v-else-if="it.kind === 'command'" class="flex justify-end hv-enter">
          <div class="max-w-[80%] text-right">
            <span class="chip font-mono !text-accent">{{ it.name }} {{ it.args }}</span>
            <pre v-if="it.output" class="mt-1 text-left text-[11.5px] font-mono text-muted whitespace-pre-wrap selectable">{{ it.output.replace(/\x1b\[[0-9;]*m/g, '') }}</pre>
          </div>
        </div>

        <!-- assistant text -->
        <div v-else-if="it.kind === 'text'" class="flex gap-3 hv-enter">
          <BotAvatar v-if="runStart.has(it.id)" :bot="bot" :name="name" :color="color" :size="28" still class="-mt-0.5" />
          <div v-else class="w-7 shrink-0" />
          <div class="min-w-0 flex-1">
            <MarkdownView :source="it.text" @wikilink="t => emit('wikilink', t)" />
            <div v-if="it.model && it.id === lastId" class="mt-1 text-[10.5px] text-muted">{{ modelShort(it.model) }}</div>
          </div>
        </div>

        <!-- thinking -->
        <div v-else-if="it.kind === 'thinking'" class="pl-9 hv-enter">
          <button class="inline-flex items-center gap-1.5 text-[12px] text-muted hover:text-fg-2" @click="openThinking[it.id] = !openThinking[it.id]">
            <span>💭</span>
            <span :class="working && it.id === lastId ? 'hv-shimmer' : ''">{{ working && it.id === lastId ? 'Thinking' : 'Thought' }}</span>
            <span v-if="it.text">· {{ openThinking[it.id] ? 'hide' : 'show' }}</span>
          </button>
          <div v-if="openThinking[it.id] && it.text" class="mt-1 pl-3 border-l-2 border-line text-[12.5px] text-fg-2 whitespace-pre-wrap selectable italic">{{ it.text }}</div>
        </div>

        <!-- tools -->
        <div v-else-if="it.kind === 'tool'" class="pl-9">
          <ToolCard :name="it.name" :input="it.input" :result="it.result" :live="live && working" @open-diff="f => emit('open-diff', f)" @open-file="f => emit('open-file', f)" />
        </div>

        <!-- system -->
        <div v-else-if="it.kind === 'system'" class="flex items-center gap-3 text-[11px] py-1 hv-enter"
             :class="it.tone === 'warn' ? 'text-warn' : it.tone === 'info' ? 'text-info' : 'text-muted'">
          <div class="h-px flex-1 bg-line" /><span class="max-w-[70%] truncate">{{ it.text }}</span><div class="h-px flex-1 bg-line" />
        </div>

        <!-- unknown record types are kept, rendered generically -->
        <div v-else-if="it.kind === 'unknown'" class="pl-9">
          <details class="text-[11px] text-muted">
            <summary class="cursor-pointer">record · {{ it.type }}</summary>
            <pre class="mt-1 font-mono whitespace-pre-wrap selectable">{{ JSON.stringify(it.raw, null, 2).slice(0, 3000) }}</pre>
          </details>
        </div>
      </template>

      <!-- sent, not yet recorded by Claude Code -->
      <div v-for="o in outbox" :key="o.ts" class="flex justify-end hv-enter">
        <div class="max-w-[80%] rounded-2xl rounded-br-md px-4 py-2.5 text-[13.5px] whitespace-pre-wrap selectable border border-line"
             :style="{ background: `color-mix(in srgb, ${color || '#c678dd'} 14%, var(--hv-panel))` }">
          {{ o.text }}
          <div v-if="!acked(o.ts) && now - o.ts > 25000" class="text-[10.5px] text-muted mt-1 text-right">
            Claude Code hasn't received this yet · <button class="text-accent hover:underline" @click="emit('terminal')">check the console</button>
          </div>
        </div>
      </div>

      <!-- proposals waiting for your approval -->
      <div v-if="proposals.length" class="pl-10 space-y-2 hv-enter">
        <BotProposals v-if="newBots.length" :proposals="newBots" />
        <ApprovalCard v-for="a in otherProposals" :key="a.id" :a="a" />
      </div>

      <!-- waiting on you -->
      <TransitionGroup name="flow">
        <PromptCard v-for="p in prompts" :key="p.id" :prompt="p" :name="name" @terminal="emit('terminal')" />
        <InlineTerminal v-if="showInline" key="inline-term" :id="bot!" :name="name" :reason="detail" @expand="emit('terminal')" />
        <!-- live thinking indicator ✨ — sits in the flow like the bot's next message -->
        <div v-if="liveText" key="live" class="flex items-start gap-3">
          <div class="w-7 shrink-0 flex justify-center">
            <BotAvatar v-if="!turnOpen && bot" :bot="bot" :size="34" class="-mt-1.5" :halo="false" />
          </div>
          <div class="live min-w-0 flex-1 text-[14px] leading-relaxed whitespace-pre-wrap selectable">{{ liveText }}<span class="caret" /></div>
        </div>
        <ThinkingIndicator v-if="working" key="thinking" :bot="bot" :since="since" :tool="tool" :detail="detail" :starting="status === 'starting'"
          :color="color" :continuing="turnOpen || !!liveText" :cc-verb="stream?.verb" :tokens="stream?.tokens" :writing="!!liveText" @terminal="emit('terminal')" />
      </TransitionGroup>
    </div>

    <button v-if="!stick" class="sticky bottom-3 left-1/2 -translate-x-1/2 btn glass !rounded-full shadow-lg" @click="toBottom(true); stick = true">↓ Latest</button>
  </div>
</template>

<style scoped>
.flow-enter-active { transition: opacity .35s ease, transform .35s cubic-bezier(.2, .8, .2, 1); }
.flow-leave-active { transition: opacity .18s ease; }
.flow-enter-from { opacity: 0; transform: translateY(8px); }
.flow-leave-to { opacity: 0; }
.live { color: var(--hv-fg); }
.caret { display: inline-block; width: 7px; height: 1.05em; margin-left: 2px; vertical-align: -2px; border-radius: 2px; background: var(--hv-accent); animation: caret 1s steps(1) infinite; }
@keyframes caret { 50% { opacity: 0; } }
</style>
