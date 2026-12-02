<script setup lang="ts">
// Plan usage like the Claude app's Settings › Usage, plus what each running bot's session is using.
// Data comes from Claude Code's status line in GhostTeam sessions: no credentials, no network calls.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useHive } from '@/stores/hive'
import type { Limit, SessionStat } from '@/lib/api'
import BotAvatar from './BotAvatar.vue'
import { ago, compact, usd } from '@/lib/format'
import { fmtDuration } from '@/lib/transcript'

const hive = useHive()
const now = ref(Date.now())
let t = 0
onMounted(() => (t = window.setInterval(() => (now.value = Date.now()), 15000)))
onUnmounted(() => clearInterval(t))

const limits = computed(() => hive.usage.limits)
const sessions = computed(() => Object.values(hive.usage.sessions).filter(s => hive.sessions[s.bot]?.alive !== false).sort((a, b) => b.updated - a.updated))

function resetsIn(l?: Limit | null) {
  if (!l?.resets_at) return l?.resets_text ? `Resets ${l.resets_text}` : ''
  const ms = l.resets_at * 1000 - now.value
  if (ms <= 0) return 'Reset since this was measured'
  const h = Math.floor(ms / 3600e3), m = Math.round((ms % 3600e3) / 60e3)
  if (ms < 24 * 3600e3) return `Resets in ${h ? `${h} hr ` : ''}${m} min`
  return 'Resets ' + new Date(l.resets_at * 1000).toLocaleString(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' })
}
const err = ref('')
async function check() {
  err.value = ''
  try { await hive.checkUsage() } catch (e: any) { err.value = String(e?.message ?? e) }
}
const pct = (l?: Limit | null) => (l && !(l.resets_at && l.resets_at * 1000 < now.value) ? Math.min(100, Math.max(0, l.used_percentage)) : 0)
const tone = (p: number) => (p >= 90 ? 'var(--color-bad)' : p >= 75 ? 'var(--color-warn)' : 'var(--hv-accent)')
const label = (k: string) => k.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
const rows = computed(() => {
  const l = limits.value
  if (!l) return []
  const r: { title: string; group: string; l: Limit }[] = []
  if (l.five_hour) r.push({ group: 'session', title: 'Current session', l: l.five_hour })
  if (l.seven_day) r.push({ group: 'week', title: 'All models', l: l.seven_day })
  for (const [k, v] of Object.entries(l.other ?? {})) r.push({ group: 'week', title: label(k), l: v })
  return r
})
const botName = (id: string) => hive.botById(id)?.profile.name ?? id
const source = (from: string) => (from === 'check' ? 'usage check' : botName(from))
function cacheText(s: SessionStat) {
  if (s.cache_warm == null) return ''
  const left = s.cache_expires_at ? s.cache_expires_at * 1000 - now.value : 0
  if (s.cache_warm && left > 0) return `warm · ${Math.max(1, Math.round(left / 60e3))} min left`
  return 'cold · next message re-reads the context'
}
</script>

<template>
  <div class="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-5 items-start">
    <!-- plan limits -->
    <div class="card p-5">
      <div class="flex items-baseline gap-2">
        <div class="text-[15px] font-semibold">Plan usage limits</div>
        <div class="flex-1" />
        <div v-if="limits" class="text-[11.5px] text-muted">Updated {{ ago(limits.updated) }} · from {{ source(limits.from) }}</div>
        <button class="btn !py-1 text-[12px]" :disabled="hive.checkingUsage" title="Runs Claude Code's /usage in a hidden session. No message is sent to Claude." @click="check">
          <span :class="{ spin: hive.checkingUsage }">⟳</span> {{ hive.checkingUsage ? 'Checking…' : 'Check now' }}
        </button>
      </div>
      <div v-if="err" class="mt-3 text-[12px] text-bad">{{ err }}</div>

      <div v-if="!limits" class="mt-6 mb-2 text-[13px] text-fg-2 leading-relaxed">
        No reading yet. Press <b>Check now</b>, or message any bot: Claude Code reports your limits while it works.
        <div class="mt-2 text-[12px] text-muted">GhostTeam never reads your login or calls Anthropic itself.</div>
      </div>

      <template v-else>
        <template v-for="(r, i) in rows" :key="r.title">
          <div v-if="r.group === 'week' && rows[i - 1]?.group !== 'week'" class="mt-6 text-[13px] font-semibold">Weekly limits</div>
          <div class="mt-4 grid grid-cols-[160px_1fr_70px] items-center gap-4">
            <div>
              <div class="text-[13px]" :class="r.group === 'session' ? 'font-semibold' : ''">{{ r.title }}</div>
              <div class="text-[11.5px] text-muted">{{ resetsIn(r.l) }}</div>
            </div>
            <div class="bar"><div class="fill" :style="{ width: pct(r.l) + '%', background: tone(pct(r.l)) }" /></div>
            <div class="text-[12px] text-fg-2 text-right tabular-nums">{{ Math.round(pct(r.l)) }}% used</div>
          </div>
        </template>
        <div class="mt-6 text-[11.5px] text-muted leading-relaxed">
          Refreshed whenever a bot replies. Usage from other apps (the Claude app, other terminals) shows up at the next reply or check.
        </div>
      </template>
    </div>

    <!-- live sessions -->
    <div class="card p-5">
      <div class="text-[15px] font-semibold">Current sessions</div>
      <div v-if="!sessions.length" class="mt-6 mb-2 text-[13px] text-fg-2">No bot is running. Each running bot's context, cost and cache show up here.</div>
      <div v-for="s in sessions" :key="s.bot" class="mt-4 first-of-type:mt-3 rounded-xl border border-line p-3.5">
        <div class="flex items-center gap-3">
          <BotAvatar :bot="s.bot" :size="30" :halo="false" />
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-medium">{{ botName(s.bot) }}</div>
            <div class="text-[11.5px] text-muted">{{ s.model }}<span v-if="s.effort"> · {{ s.effort }}</span> · {{ fmtDuration(s.duration_ms) }} open, {{ fmtDuration(s.api_duration_ms) }} thinking</div>
          </div>
          <div class="text-right">
            <div class="text-[13px] tabular-nums">{{ usd(s.cost_usd) }}</div>
            <div class="text-[10.5px] text-muted">API-equivalent</div>
          </div>
        </div>
        <div v-if="s.context_used_pct != null" class="mt-3 grid grid-cols-[70px_1fr_auto] items-center gap-3">
          <div class="text-[11.5px] text-muted">Context</div>
          <div class="bar !h-1.5"><div class="fill" :style="{ width: s.context_used_pct + '%', background: tone(s.context_used_pct) }" /></div>
          <div class="text-[11.5px] text-fg-2 tabular-nums">{{ Math.round(s.context_used_pct) }}%<span v-if="s.context_size" class="text-muted"> of {{ compact(s.context_size) }}</span></div>
        </div>
        <div class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-[11.5px] text-muted">
          <span v-if="s.lines_added || s.lines_removed"><span class="text-ok">+{{ s.lines_added }}</span> <span class="text-bad">−{{ s.lines_removed }}</span> lines</span>
          <span v-if="cacheText(s)" :class="s.cache_warm ? '' : 'text-warn'">Cache {{ cacheText(s) }}</span>
          <span v-if="s.cache_hit_ratio != null">{{ Math.round(s.cache_hit_ratio * 100) }}% from cache</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.spin { display: inline-block; animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
.bar { height: 8px; border-radius: 999px; background: var(--hv-panel-2); border: 1px solid var(--hv-line); overflow: hidden; }
.fill { height: 100%; border-radius: 999px; transition: width .6s cubic-bezier(.2, .8, .2, 1); }
</style>
