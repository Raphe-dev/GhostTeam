<script setup lang="ts">
import LimitNotice from '@/components/LimitNotice.vue'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useHive } from '@/stores/hive'
import { api } from '@/lib/api'
import BotCard from '@/components/BotCard.vue'
import type { Team } from '@/lib/api'
import StatTile from '@/components/StatTile.vue'
import FeedList from '@/components/FeedList.vue'
import ApprovalCard from '@/components/ApprovalCard.vue'
import Composer from '@/components/Composer.vue'
import ReportsPanel from '@/components/ReportsPanel.vue'

const hive = useHive()
const router = useRouter()
const now = ref(Date.now())
let t = 0
onMounted(() => { t = window.setInterval(() => (now.value = Date.now()), 1000); hive.refreshReports() })
onUnmounted(() => clearInterval(t))

const greeting = computed(() => {
  const h = new Date().getHours()
  return h < 5 ? 'Burning the midnight oil' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening'
})
const today = new Date().toISOString().slice(0, 10)
const reportsToday = computed(() => hive.reports.filter(r => new Date(r.modified).toISOString().slice(0, 10) === today).length)
const running = computed(() => hive.bots.filter(b => hive.sessions[b.id]?.alive).length)
// "2 working · 4 of 6 online", next to the Your team(s) label (numbers only, safe for v-html)
const onlineLine = computed(() => {
  const w = hive.working.length
  return (w ? `<span class="hv-shimmer-iri font-medium">${w} working</span> · ` : '') + `${running.value} of ${hive.bots.length} online`
})
const orch = computed(() => hive.orchestrator)
// teams with at least one bot, then the bots outside any team
const teamGroups = computed(() => {
  const groups: { id: string; name: string; team?: Team; bots: typeof hive.bots }[] = []
  for (const t of hive.teams) {
    const bots = hive.bots.filter(b => b.profile.team === t.id)
    if (bots.length) groups.push({ id: t.id, name: t.name, team: t, bots })
  }
  const ids = new Set(groups.map(g => g.id))
  const loose = hive.bots.filter(b => !b.profile.team || !ids.has(b.profile.team))
  if (loose.length && groups.length) groups.push({ id: '-', name: 'Not in a team', bots: loose })
  return groups.map(g => ({ ...g, working: g.bots.filter(b => hive.statusOf(b.id) === 'working').length, needs: g.bots.filter(b => hive.statusOf(b.id) === 'needs_you').length }))
})
const err = ref('')

async function askOrchestrator(text: string) {
  if (!orch.value) return
  err.value = ''
  try {
    await hive.send(orch.value.id, text)
    router.push('/team')
  } catch (e) { err.value = String(e) }
}
function open(id: string) { router.push(`/bot/${encodeURIComponent(id)}`) }
</script>

<template>
  <div class="h-full overflow-y-auto relative">
    <div class="drag absolute inset-x-0 top-0 h-[52px] z-10" />
    <!-- aurora intensifies while the team works -->
    <div class="pointer-events-none absolute inset-x-0 top-0 h-[340px] overflow-hidden transition-opacity duration-1000" :class="hive.anyWorking ? 'opacity-100' : 'opacity-40'">
      <div class="absolute -top-32 left-[10%] w-[520px] h-[300px] rounded-full bg-[#c678dd] opacity-25 blur-[100px]" style="animation: hv-aurora 12s ease-in-out infinite" />
      <div class="absolute -top-24 right-[8%] w-[420px] h-[260px] rounded-full bg-[#61afef] opacity-20 blur-[100px]" style="animation: hv-aurora 15s ease-in-out infinite reverse" />
      <div class="absolute top-10 left-[45%] w-[300px] h-[200px] rounded-full bg-[#98c379] opacity-15 blur-[90px]" style="animation: hv-aurora 18s ease-in-out infinite" />
    </div>

    <div class="relative max-w-[1280px] mx-auto px-8 pt-[34px] pb-12">
      <div class="flex items-end gap-4">
        <div>
          <div class="text-[26px] font-semibold tracking-tight">{{ greeting }} <span class="inline-block" :class="hive.anyWorking ? 'animate-bounce' : 'ghost-float'">👻</span></div>
        </div>
      </div>

      <!-- Ask the orchestrator -->
      <div v-if="orch" class="mt-5">
        <LimitNotice :bot="orch.id" />
        <Composer :bot="orch.id"
          :status="hive.statusOf(orch.id)" :running="!!hive.sessions[orch.id]?.alive" :color="orch.profile.color"
          :model="orch.profile.model" :placeholder="`Ask ${orch.profile.avatar} ${orch.profile.name} to plan something — e.g. “Add dark mode to my app, then have Reviewer check it”`"
          @send="askOrchestrator" @interrupt="hive.interrupt(orch.id)"
        />
        <div v-if="err" class="mt-2 text-bad text-[12px]">{{ err }}</div>
      </div>

      <div class="mt-6 grid grid-cols-4 gap-4">
        <StatTile icon="⚡" label="Working" :value="hive.working.length" :sub="`${running} online`" :active="hive.anyWorking" />
        <StatTile icon="✋" label="Needs you" :value="hive.needsYou.length + hive.pendingApprovals.length" :tone="hive.needsYou.length + hive.pendingApprovals.length ? '#e5c07b' : undefined" :sub="`${hive.pendingApprovals.length} approvals`" />
        <StatTile icon="📄" label="Reports today" :value="reportsToday" :sub="`${hive.reports.length} total`" />
        <StatTile icon="👻" :label="teamGroups.length > 1 ? 'Bots' : 'Team'" :value="hive.bots.length" :sub="teamGroups.filter(g => g.team).length > 1 ? `in ${teamGroups.filter(g => g.team).length} teams` : 'bots in your vault'" />
      </div>

      <div class="mt-8 grid grid-cols-[1fr_380px] gap-6">
        <div>
          <!-- one team (or none): a single grid, as before -->
          <template v-if="teamGroups.length < 2">
            <div class="flex items-baseline gap-2 mb-3"><div class="label">Your team</div><div class="text-[11.5px] text-muted" v-html="onlineLine" /></div>
            <div class="grid grid-cols-2 xl:grid-cols-3 gap-4">
              <BotCard v-for="b in hive.bots" :key="b.id" :b="b" :now="now" @open="open" />
            </div>
          </template>
          <!-- several teams: a section each -->
          <template v-else>
            <div class="flex items-baseline gap-2 mb-1"><div class="label">Your teams</div><div class="text-[11.5px] text-muted" v-html="onlineLine" /></div>
            <div v-for="g in teamGroups" :key="g.id" class="mt-4">
              <div class="flex items-center gap-2 mb-3">
                <div class="text-[14px] font-semibold">{{ g.name }}</div>
                <div class="text-[11.5px] text-muted">
                  {{ g.bots.length }} bot{{ g.bots.length === 1 ? '' : 's' }}<template v-if="g.working"> · <span class="text-accent">{{ g.working }} working</span></template><template v-if="g.needs"> · <span class="text-warn">{{ g.needs }} need{{ g.needs === 1 ? 's' : '' }} you</span></template>
                </div>
                <div class="flex-1" />
                <button v-if="g.team" class="btn btn-ghost !py-0.5 !px-2 text-[11.5px]" @click="router.push({ name: 'vault', query: { file: `Teams/${g.team.id}/MEMORY.md` } })">Team memory</button>
                <button v-if="g.team && orch" class="btn btn-ghost !py-0.5 !px-2 text-[11.5px]" @click="router.push({ name: 'team', query: { team: g.team.id } })">Team Room →</button>
              </div>
              <div class="grid grid-cols-2 xl:grid-cols-3 gap-4">
                <BotCard v-for="b in g.bots" :key="b.id" :b="b" :now="now" @open="open" />
              </div>
            </div>
          </template>
        </div>

        <div class="space-y-6">
          <div v-if="hive.pendingApprovals.length">
            <div class="label mb-3">Waiting for approval</div>
            <div class="space-y-3"><ApprovalCard v-for="a in hive.pendingApprovals" :key="a.id" :a="a" /></div>
          </div>
          <div>
            <div class="label mb-2">Latest reports</div>
            <div class="card max-h-[280px] overflow-hidden"><ReportsPanel /></div>
          </div>
          <div>
            <div class="label mb-2">Activity</div>
            <div class="card p-2 max-h-[420px] overflow-y-auto"><FeedList :items="hive.feed.slice(-60)" /></div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ghost-float { animation: mc-float 3.2s ease-in-out infinite; }
@keyframes mc-float { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-4px); } }
</style>
