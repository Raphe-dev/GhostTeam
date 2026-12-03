<script setup lang="ts">
import LimitNotice from '@/components/LimitNotice.vue'
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useHive } from '@/stores/hive'
import { api } from '@/lib/api'
import BotAvatar from '@/components/BotAvatar.vue'
import StatusPill from '@/components/StatusPill.vue'
import MarkdownView from '@/components/MarkdownView.vue'
import ApprovalCard from '@/components/ApprovalCard.vue'
import Composer from '@/components/Composer.vue'
import ThinkingIndicator from '@/components/ThinkingIndicator.vue'
import { ago } from '@/lib/format'

const hive = useHive()
const router = useRouter()
const route = useRoute()
const orch = computed(() => hive.orchestrator)

// ── team filter: All, or one team (its bots' events, and the conversations you started for it) ──
const sel = ref(String(route.query.team ?? localStorage.getItem('hive.roomTeam') ?? ''))
watch(sel, v => localStorage.setItem('hive.roomTeam', v))
watch(() => route.query.team, t => { if (t) sel.value = String(t) })
const selTeam = computed(() => hive.teams.find(t => t.id === sel.value))
const members = computed(() => (selTeam.value ? new Set(hive.bots.filter(b => b.profile.team === selTeam.value!.id).map(b => b.id)) : null))
const roomBots = computed(() => (members.value ? hive.bots.filter(b => members.value!.has(b.id) || b.id === orch.value?.id) : hive.bots))
// messages sent from a team's view start with this tag, so the Orchestrator (and this filter) know the scope
const TAG = /^\[Team: ([^\]]+)\]\s*/
const scroller = ref<HTMLElement>()
const err = ref('')

onMounted(async () => {
  if (orch.value && !hive.transcript(orch.value.id).items.length) await hive.loadTranscript(orch.value.id).catch(() => {})
  nextTick(() => scroller.value?.scrollTo({ top: 1e9 }))
})

const orchItems = computed(() => {
  if (!orch.value) return []
  void hive.transcriptTick[orch.value.id]
  return hive.transcript(orch.value.id).items
})

type Row =
  | { k: 'you'; id: string; ts: number; text: string; team?: string | null }
  | { k: 'bot'; id: string; ts: number; bot: string; text: string; title?: string; team?: string | null }
  | { k: 'event'; id: string; ts: number; bot?: string | null; text: string; icon: string; link?: string | null }
  | { k: 'approval'; id: string; ts: number; approvalId: string }

const rows = computed<Row[]>(() => {
  const out: Row[] = []
  const o = orch.value
  let scope: string | null = null // the team of the conversation turn we're in
  for (const it of orchItems.value) {
    const ts = it.ts ? Date.parse(it.ts) : 0
    if (it.kind === 'user') {
      const m = TAG.exec(it.text)
      scope = m ? m[1].trim() : null
      out.push({ k: 'you', id: it.id, ts, text: m ? it.text.slice(m[0].length) : it.text, team: scope })
    } else if (it.kind === 'text' && o) out.push({ k: 'bot', id: it.id, ts, bot: o.id, text: it.text, team: scope })
  }
  for (const f of hive.feed) {
    if (members.value && !(f.bot && members.value.has(f.bot))) continue
    if (f.kind === 'update') out.push({ k: 'bot', id: f.id, ts: f.ts, bot: f.bot ?? '', text: f.body ?? '', title: f.title })
    else if (f.kind === 'report') out.push({ k: 'event', id: f.id, ts: f.ts, bot: f.bot, text: `${f.title}${f.body ? ' — ' + f.body : ''}`, icon: '📄', link: f.link })
    else if (f.kind === 'status' && /started|resumed|needs you/.test(f.title)) out.push({ k: 'event', id: f.id, ts: f.ts, bot: f.bot, text: f.title, icon: /needs/.test(f.title) ? '✋' : '▶' })
    else if (f.kind === 'approval' && /^(Approved|Denied)/.test(f.title)) out.push({ k: 'event', id: f.id, ts: f.ts, bot: f.bot, text: f.title, icon: f.title.startsWith('Approved') ? '✅' : '🚫' })
  }
  for (const a of hive.approvals) if (!members.value || (a.bot && members.value.has(a.bot))) out.push({ k: 'approval', id: 'ap-' + a.id, ts: a.ts, approvalId: a.id })
  const t = selTeam.value
  const scoped = t ? out.filter(r => (r.k === 'you' || (r.k === 'bot' && r.bot === o?.id)) ? r.team === t.name : true) : out
  return scoped.sort((a, b) => a.ts - b.ts).slice(-300)
})
watch(() => rows.value.length, () => nextTick(() => scroller.value?.scrollTo({ top: 1e9, behavior: 'smooth' })))

const plan = computed(() => {
  const todo = [...orchItems.value].reverse().find(i => i.kind === 'tool' && i.name === 'TodoWrite') as any
  return (todo?.input?.todos ?? []) as { content: string; status: string }[]
})
const planDone = computed(() => plan.value.filter(p => p.status === 'completed').length)

async function send(text: string) {
  if (!orch.value) return
  err.value = ''
  try { await hive.send(orch.value.id, selTeam.value && !text.startsWith('/') ? `[Team: ${selTeam.value.name}] ${text}` : text) } catch (e) { err.value = String(e) }
}
const approvalOf = (id: string) => hive.approvals.find(a => a.id === id)!
const st = computed(() => (orch.value ? hive.statuses[orch.value.id] : undefined))
</script>

<template>
  <div class="h-full flex">
    <section class="flex-1 min-w-0 flex flex-col">
      <header class="drag h-[52px] shrink-0 flex items-center gap-3 px-6 border-b border-line">
        <div class="font-semibold text-[14px]">Team Room</div>
        <div v-if="hive.teams.length" class="no-drag flex items-center gap-1 p-0.5 rounded-full border border-line bg-panel">
          <button class="pill" :class="{ on: !selTeam }" @click="sel = ''">All</button>
          <button v-for="t in hive.teams" :key="t.id" class="pill" :class="{ on: selTeam?.id === t.id }" @click="sel = t.id">{{ t.name }}</button>
        </div>
        <div class="flex -space-x-1">
          <BotAvatar v-for="b in roomBots" :key="b.id" :bot="b.id" :size="28" />
        </div>
        <div v-if="!hive.teams.length" class="text-[12px] text-muted">The Orchestrator plans here; you approve every bot it wants to start.</div>
      </header>

      <div ref="scroller" class="flex-1 overflow-y-auto">
        <div class="max-w-[820px] mx-auto px-6 py-6 space-y-4">
          <div v-if="!orch" class="card p-6 text-center text-muted">No Orchestrator bot in this vault. Create a bot with “Orchestrator tools” turned on.</div>
          <div v-else-if="!rows.length" class="text-center py-16 hv-enter">
            <div class="text-4xl">🧭</div>
            <div class="mt-3 text-lg font-semibold">Give {{ selTeam ? `the ${selTeam.name} team` : 'the team' }} a goal</div>
            <div class="text-muted text-[13px] mt-1">{{ selTeam ? `The Orchestrator plans it using only ${selTeam.name}'s bots.` : 'The Orchestrator breaks it into tasks and proposes which bot does what.' }}</div>
          </div>
          <template v-for="r in rows" :key="r.id">
            <div v-if="r.k === 'you'" class="flex justify-end hv-enter">
              <div class="max-w-[78%] flex flex-col items-end gap-1">
                <span v-if="r.team && !selTeam" class="chip !py-0 text-[10.5px]">{{ r.team }}</span>
                <div class="rounded-2xl rounded-br-md px-4 py-2.5 bg-accent/15 border border-accent/20 whitespace-pre-wrap selectable">{{ r.text }}</div>
              </div>
            </div>
            <div v-else-if="r.k === 'bot'" class="flex gap-3 hv-enter">
              <BotAvatar :bot="r.bot" :name="r.bot" :size="34" still />
              <div class="min-w-0 flex-1">
                <div class="flex items-baseline gap-2 text-[12px]">
                  <span class="font-semibold" :style="{ color: hive.botById(r.bot)?.profile.color }">{{ hive.botById(r.bot)?.profile.name ?? r.bot }}</span>
                  <span v-if="r.title && !r.title.startsWith('Update from')" class="text-fg-2 font-medium">{{ r.title }}</span>
                  <span class="text-muted text-[10.5px]">{{ ago(r.ts) }}</span>
                </div>
                <div class="mt-1 card !rounded-2xl !rounded-tl-md px-4 py-3"><MarkdownView :source="r.text" /></div>
              </div>
            </div>
            <div v-else-if="r.k === 'event'" class="flex items-center gap-2 text-[11.5px] text-muted pl-11 cursor-pointer hover:text-fg-2"
                 @click="r.link && r.icon === '📄' ? router.push({ name: 'vault', query: { file: r.link } }) : r.bot && router.push(`/bot/${encodeURIComponent(r.bot)}`)">
              <span>{{ r.icon }}</span><span class="truncate">{{ r.text }}</span><span class="ml-auto shrink-0">{{ ago(r.ts) }}</span>
            </div>
            <div v-else-if="r.k === 'approval' && approvalOf(r.approvalId)" class="pl-11"><ApprovalCard :a="approvalOf(r.approvalId)" /></div>
          </template>
          <div v-if="orch && ['working', 'needs_you', 'starting'].includes(hive.statusOf(orch.id))" class="flex gap-3">
            <div class="flex-1"><ThinkingIndicator :bot="orch.id" :since="st?.since" :tool="st?.tool" :detail="st?.detail" :needs-you="hive.statusOf(orch.id) === 'needs_you'"
              @terminal="router.push(`/bot/${encodeURIComponent(orch!.id)}`)" /></div>
          </div>
        </div>
      </div>

      <div v-if="orch" class="px-3 pb-2">
        <div class="max-w-[820px] mx-auto">
          <div v-if="err" class="mb-2 text-bad text-[12px]">{{ err }}</div>
          <LimitNotice :bot="orch.id" />
          <Composer :bot="orch.id" :status="hive.statusOf(orch.id)" :running="!!hive.sessions[orch.id]?.alive" :model="orch.profile.model" :color="orch.profile.color" :draft-key="`team|${sel}`"
            :placeholder="selTeam ? `Message the ${selTeam.name} team via ${orch.profile.name}…` : `Message the team via ${orch.profile.name}…`" @send="send" @interrupt="hive.interrupt(orch.id)" />
        </div>
      </div>
    </section>

    <aside class="w-[300px] shrink-0 border-l border-line bg-bg-2/60 overflow-y-auto">
      <div class="h-[52px] drag" />
      <div class="px-4 pb-4">
        <div class="label mb-2">Plan</div>
        <div v-if="!plan.length" class="text-[12px] text-muted">The Orchestrator's checklist appears here.</div>
        <template v-else>
          <div class="h-1.5 rounded-full bg-panel-2 overflow-hidden mb-3"><div class="h-full bg-gradient-to-r from-[#c678dd] to-[#98c379] transition-all duration-700" :style="{ width: (planDone / plan.length) * 100 + '%' }" /></div>
          <div v-for="(p, i) in plan" :key="i" class="flex gap-2 text-[12.5px] py-1">
            <span :class="p.status === 'completed' ? 'text-ok' : p.status === 'in_progress' ? 'text-accent' : 'text-muted'">{{ p.status === 'completed' ? '✓' : p.status === 'in_progress' ? '◐' : '○' }}</span>
            <span :class="p.status === 'completed' ? 'line-through text-muted' : p.status === 'in_progress' ? 'hv-shimmer font-medium' : ''">{{ p.content }}</span>
          </div>
        </template>
        <div class="label mt-6 mb-2">{{ selTeam ? selTeam.name : 'Team' }}</div>
        <button v-for="b in roomBots" :key="b.id" class="w-full flex items-center gap-2.5 py-1.5 text-left" @click="router.push(`/bot/${encodeURIComponent(b.id)}`)">
          <BotAvatar :bot="b.id" :size="34" />
          <div class="min-w-0 flex-1">
            <div class="text-[12.5px] font-medium">{{ b.profile.name }}</div>
            <div v-if="hive.statusOf(b.id) === 'working'" class="text-[11px] hv-shimmer truncate">{{ hive.statuses[b.id]?.detail || 'Working…' }}</div>
            <StatusPill v-else :status="hive.shownStatus(b.id)" />
          </div>
        </button>
      </div>
    </aside>
  </div>
</template>

<style scoped>
.pill { padding: 3px 11px; border-radius: 999px; font-size: 12px; color: var(--hv-muted); transition: background .15s, color .15s; white-space: nowrap; }
.pill:hover { color: var(--hv-fg-2); }
.pill.on { background: var(--hv-panel-2); color: var(--hv-fg); box-shadow: 0 1px 2px rgba(0,0,0,.2); }
</style>
