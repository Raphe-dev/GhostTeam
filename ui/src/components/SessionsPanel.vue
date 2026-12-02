<script setup lang="ts">
// A bot's Claude Code sessions: the current conversation (how big it is, what it costs to keep going) with
// "Save & start fresh", and the earlier ones you can read or switch back to.
import { computed, markRaw, ref, watch } from 'vue'
import { api, type BotSessions, type CcSession } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { Transcript } from '@/lib/transcript'
import { ago, compact, usd } from '@/lib/format'
import ChatView from './ChatView.vue'
import ThinkingOrb from './ThinkingOrb.vue'

const props = defineProps<{ bot: string }>()
const emit = defineEmits<{ (e: 'tab', tab: 'memory' | 'files'): void }>()
const hive = useHive()

const ids = ref<BotSessions | null>(null)
const index = ref(new Map<string, CcSession>())
const err = ref('')
async function load() {
  ids.value = await api.botSessions(props.bot).catch(() => null)
  const r = await api.ccIndex().catch(() => null)
  if (r) index.value = new Map(r.sessions.map(s => [s.id, s]))
}
watch(() => [props.bot, hive.sessions[props.bot]?.session_id], load, { immediate: true })

const b = computed(() => hive.botById(props.bot))
const alive = computed(() => !!hive.sessions[props.bot]?.alive)
const status = computed(() => hive.statusOf(props.bot))
const busy = computed(() => alive.value && ['working', 'needs_you', 'starting'].includes(status.value))
const t = computed(() => { void hive.transcriptTick[props.bot]; return hive.transcript(props.bot) })
const sid = computed(() => hive.sessions[props.bot]?.session_id ?? ids.value?.current ?? null)
const cur = computed(() => (sid.value ? index.value.get(sid.value) : undefined))

// context: what Claude re-reads on every message of this conversation
const ctx = computed(() => t.value.context || 0)
// the real auto-compact window on this machine (Claude Code's /context), not a guess
const cw = computed(() => hive.ctxWindows[props.bot])
watch(() => props.bot, id => hive.checkWindow(id), { immediate: true })
const win = computed(() => hive.windowFor(props.bot))
const pct = computed(() => (win.value ? Math.min(100, (ctx.value / win.value) * 100) : 0))
const compactAt = computed(() => (win.value && cw.value?.w?.buffer ? win.value - cw.value.w.buffer : null))
const modelName = computed(() => { const m = cw.value?.w?.model ?? 'default'; return m === 'default' ? 'the default model' : m.charAt(0).toUpperCase() + m.slice(1) })
const tone = computed(() => (pct.value >= 75 ? 'var(--color-bad)' : pct.value >= 50 ? 'var(--color-warn)' : 'var(--hv-accent)'))
const msgs = computed(() => t.value.items.filter(i => i.kind === 'user').length)
const title = computed(() => t.value.title || cur.value?.title || cur.value?.first_prompt || (sid.value ? 'Untitled session' : ''))

const flow = computed(() => hive.freshFlow[props.bot])
const running = computed(() => !!flow.value && !['done', 'error'].includes(flow.value.step))
const stepText = computed(() => {
  const f = flow.value, name = b.value?.profile.name ?? 'The bot'
  if (!f) return ''
  return {
    resuming: 'Opening the session so it can save…',
    saving: `${name} is updating MEMORY.md and writing a handoff note…`,
    restarting: 'Starting a fresh session…',
    done: 'Fresh session started. It loaded MEMORY.md and the handoff note.',
    error: f.error ?? 'Something went wrong.',
  }[f.step]
})

async function run(fn: () => Promise<unknown>) {
  err.value = ''
  try { await fn() } catch (e: any) { err.value = String(e?.message ?? e) }
  load()
}
const saveFresh = () => run(() => hive.saveAndStartFresh(props.bot))
const fresh = () => run(() => hive.startFresh(props.bot))
const doCompact = () => run(() => hive.compactSession(props.bot))

// earlier sessions, newest first
const past = computed(() => (ids.value?.history ?? []).filter(id => id !== sid.value).map(id => index.value.get(id)).filter((s): s is CcSession => !!s))
const unknown = computed(() => (ids.value?.history ?? []).filter(id => id !== sid.value && !index.value.has(id)).length)

// read an earlier session in place
const viewing = ref<CcSession | null>(null)
const viewer = ref<Transcript | null>(null)
const viewerTick = ref(0)
async function open(s: CcSession) {
  if (s.gone && s.archived !== 'yes') return
  viewing.value = s
  viewer.value = null
  const tr = markRaw(new Transcript())
  try { tr.add(await api.ccRead(s.path)) } catch (e) { err.value = String(e) }
  viewer.value = tr
  viewerTick.value++
}
async function switchTo(s: CcSession) {
  await run(() => hive.switchSession(props.bot, s.id))
  if (!err.value) viewing.value = null
}
const lines = (s?: CcSession) => (s?.code?.lines.added || s?.code?.lines.removed ? `+${compact(s.code!.lines.added)} −${compact(s.code!.lines.removed)}` : '')
const tokens = (s: CcSession) => compact(s.tokens.input + s.tokens.output + s.tokens.cache_write)
</script>

<template>
  <!-- reading an earlier session -->
  <div v-if="viewing" class="h-full flex flex-col">
    <div class="shrink-0 flex items-center gap-2 px-3 h-10 border-b border-line">
      <button class="btn btn-ghost !px-2 !py-1 text-[12px]" @click="viewing = null">← Sessions</button>
      <div class="min-w-0 flex-1 truncate text-[12.5px] font-medium">{{ viewing.title || viewing.first_prompt || 'Untitled session' }}</div>
      <button v-if="!viewing.gone" class="btn btn-primary !py-1 text-[12px]" :disabled="busy || running" :title="busy ? 'Wait until the bot has finished' : 'Stops the current session (you can switch back to it later) and continues this one'" @click="switchTo(viewing)">Switch to this session</button>
    </div>
    <div v-if="viewing.gone" class="shrink-0 px-3 py-1.5 text-[11.5px] text-muted border-b border-line">Archived copy · Claude Code deleted the original, so it can be read but not continued.</div>
    <div v-if="err" class="shrink-0 px-3 py-2 text-[12px] text-bad">{{ err }}</div>
    <div class="flex-1 min-h-0">
      <ChatView v-if="viewer" :items="viewer.items" :tick="viewerTick" :bot="bot" :avatar="b?.profile.avatar ?? '🤖'" :color="b?.profile.color ?? '#888'" :name="b?.profile.name ?? bot" />
      <div v-else class="h-full grid place-items-center"><ThinkingOrb :size="28" /></div>
    </div>
  </div>

  <div v-else class="h-full overflow-y-auto p-4">
    <!-- current -->
    <div class="label mb-2">Current session</div>
    <div class="card p-4">
      <template v-if="sid">
        <div class="flex items-start gap-2">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium truncate">{{ title }}</div>
            <div class="text-[11.5px] text-muted">
              {{ alive ? 'Running' : 'Stopped' }}<template v-if="cur?.first_ts"> · started {{ ago(cur.first_ts) }}</template> · {{ msgs }} message{{ msgs === 1 ? '' : 's' }}<template v-if="t.cost"> · {{ usd(t.cost) }}</template>
            </div>
          </div>
        </div>
        <div class="mt-3 flex items-baseline justify-between text-[11.5px]">
          <span class="text-fg-2">Context</span>
          <span class="tabular-nums text-muted"><span class="text-fg">{{ compact(ctx) }}</span><template v-if="win"> of {{ compact(win) }} · {{ Math.round(pct) }}%</template><template v-else-if="cw?.checking"> · checking…</template></span>
        </div>
        <div class="bar mt-1.5 relative">
          <div class="fill" :style="{ width: Math.max(pct, ctx ? 1.5 : 0) + '%', background: tone }" />
          <i v-if="compactAt && win" class="tick" :style="{ left: (compactAt / win) * 100 + '%' }" :title="`Claude Code compacts around ${compact(compactAt)}`" />
        </div>
        <div class="mt-1.5 flex items-center gap-1 text-[11px] text-muted">
          <template v-if="cw?.w">
            <span>Compacts at ~{{ compact(compactAt ?? cw.w.window) }} ·</span>
            <span v-if="cw.w.explicit" title="Set with /autocompact, a settings file or CLAUDE_CODE_AUTO_COMPACT_WINDOW">set to {{ compact(cw.w.window) }} on this machine</span>
            <span v-else :title="`Claude Code picks this for ${modelName}`">Claude Code's automatic setting</span>
          </template>
          <span v-else-if="cw?.error" class="text-warn truncate" :title="cw.error">Couldn't read the compaction window: {{ cw.error }}</span>
          <span v-else-if="cw?.checking">Reading Claude Code's settings…</span>
          <span class="flex-1" />
          <button class="hover:text-fg disabled:opacity-40" :disabled="cw?.checking" title="Check again with Claude Code's /context (no message is sent)" @click="hive.checkWindow(bot, true)">↻</button>
        </div>
        <div class="mt-1 text-[11px] text-muted">To change it, run <span class="font-mono text-fg-2">/autocompact 500k</span> in any Claude Code session (<span class="font-mono">auto</span> to go back), then press ↻.</div>
        <div v-if="pct >= 50 || (!alive && ctx > 60_000)" class="mt-2 text-[11.5px] leading-relaxed" :class="pct >= 50 ? 'text-warn' : 'text-muted'">
          <template v-if="pct >= 50">This conversation is getting long. Every message re-reads all of it, so replies get slower and use more of your plan. Saving and starting fresh keeps what matters.</template>
          <template v-else-if="!alive && ctx > 60_000">Continuing re-reads the whole conversation ({{ compact(ctx) }} tokens) on your first message. A fresh session that starts from memory is cheaper.</template>
        </div>
      </template>
      <div v-else class="text-[12.5px] text-muted">No session yet. The first message starts one.</div>

      <!-- actions -->
      <div class="mt-4 flex flex-wrap gap-2">
        <button class="btn btn-primary !py-1.5 text-[12.5px]" :disabled="!sid || busy || running"
                :title="busy ? 'Wait until the bot has finished' : 'Asks the bot to update MEMORY.md and write a handoff note, then starts a new session that reads them'" @click="saveFresh">
          Save &amp; start fresh
        </button>
        <button class="btn !py-1.5 text-[12.5px]" :disabled="!alive || busy || running" :title="!alive ? 'Start the session first' : 'Runs Claude Code’s /compact: same session, the conversation is replaced by a summary'" @click="doCompact">Compact</button>
        <button class="btn btn-ghost !py-1.5 text-[12.5px]" :disabled="!sid || busy || running" title="New session without saving. This one stays in the list below." @click="fresh">Start fresh without saving</button>
      </div>
      <div v-if="flow" class="mt-3 flex items-start gap-2 text-[12px]" :class="flow.step === 'error' ? 'text-bad' : flow.step === 'done' ? 'text-ok' : 'text-fg-2'">
        <ThinkingOrb v-if="running" :size="14" class="mt-0.5 shrink-0" />
        <span v-else class="shrink-0">{{ flow.step === 'done' ? '✓' : '!' }}</span>
        <span class="flex-1">{{ stepText }}</span>
        <button v-if="!running" class="text-muted hover:text-fg" @click="delete hive.freshFlow[bot]">✕</button>
      </div>
      <div v-if="err" class="mt-3 text-[12px] text-bad">{{ err }}</div>
    </div>

    <!-- memory -->
    <div class="mt-3 flex items-center gap-2 text-[11.5px] text-muted px-1">
      <span class="flex-1">New sessions start from <b class="text-fg-2 font-medium">MEMORY.md</b><template v-if="ids?.handoff"> and the handoff note <span class="font-mono">{{ ids.handoff }}</span></template>.</span>
      <button class="btn btn-ghost !px-2 !py-0.5 text-[11.5px]" @click="emit('tab', 'memory')">Open memory →</button>
    </div>

    <!-- earlier -->
    <div class="label mt-6 mb-2 flex items-center">Earlier sessions <span class="ml-1.5 text-muted normal-case tracking-normal font-normal">{{ past.length || '' }}</span></div>
    <div v-if="!past.length" class="text-[12px] text-muted px-1">None yet. Sessions you leave with “Save &amp; start fresh” show up here.</div>
    <div v-else class="card overflow-hidden">
      <button v-for="s in past" :key="s.id" class="row w-full text-left" :class="s.gone && s.archived !== 'yes' ? 'cursor-default opacity-70' : ''" @click="open(s)">
        <div class="min-w-0 flex-1">
          <div class="text-[12.5px] truncate">{{ s.title || s.first_prompt || 'Untitled session' }}</div>
          <div class="text-[11px] text-muted truncate">
            {{ ago(s.last_ts) }} · {{ s.user_msgs }} message{{ s.user_msgs === 1 ? '' : 's' }} · {{ tokens(s) }} tokens<template v-if="lines(s)"> · {{ lines(s) }} lines</template>
          </div>
        </div>
        <span v-if="s.gone && s.archived === 'yes'" class="chip !py-0 shrink-0" title="Claude Code deleted the original; GhostTeam's archive has a copy">🗄 archived</span>
        <span v-else-if="s.gone" class="chip !py-0 shrink-0 !text-muted" title="Claude Code deleted this conversation; GhostTeam kept its metrics only">deleted</span>
        <span v-else class="text-muted text-[12px] shrink-0">›</span>
      </button>
    </div>
    <div v-if="unknown" class="mt-2 text-[11px] text-muted px-1">{{ unknown }} older session{{ unknown === 1 ? '' : 's' }} not found in your Claude Code history.</div>
  </div>
</template>

<style scoped>
.bar { height: 7px; border-radius: 999px; background: var(--hv-panel-2); border: 1px solid var(--hv-line); overflow: hidden; }
.tick { position: absolute; top: -2px; bottom: -2px; width: 2px; margin-left: -1px; border-radius: 1px; background: var(--hv-muted); opacity: .7; }
.fill { height: 100%; border-radius: 999px; transition: width .6s cubic-bezier(.2, .8, .2, 1); }
.row { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border-bottom: 1px solid color-mix(in srgb, var(--hv-line) 60%, transparent); }
.row:last-child { border-bottom: 0; }
.row:hover { background: var(--hv-panel-2); }
</style>
