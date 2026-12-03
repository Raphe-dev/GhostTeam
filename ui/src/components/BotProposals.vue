<script setup lang="ts">
// Bots a bot (the Orchestrator) proposes to create, as a compact row of faces grouped by team.
// Click a face for its details; one big button approves them all.
import { computed, ref, watch } from 'vue'
import { api, type Approval } from '@/lib/api'
import BotAvatar from './BotAvatar.vue'
import MarkdownView from './MarkdownView.vue'

const props = defineProps<{ proposals: Approval[] }>()
const open = ref<string | null>(null)
const busy = ref(false)
const err = ref('')
const NO_TEAM = '\u0000'

const groups = computed(() => {
  const m = new Map<string, Approval[]>()
  for (const a of props.proposals) {
    const t = String(a.extra?.team ?? '').trim() || NO_TEAM
    m.set(t, [...(m.get(t) ?? []), a])
  }
  return [...m].map(([team, list]) => ({ team: team === NO_TEAM ? null : team, list }))
})
const selected = computed(() => props.proposals.find(a => a.id === open.value) ?? null)
watch(() => props.proposals.length, () => { if (open.value && !selected.value) open.value = null })

// one at a time: bots joining the same new team must not race to create it
async function resolve(list: Approval[], approve: boolean) {
  busy.value = true; err.value = ''
  for (const a of list) {
    try { await api.resolveApproval(a.id, approve) } catch (e) { err.value = String(e) }
  }
  busy.value = false
}
const teamCount = computed(() => groups.value.filter(g => g.team).length)
const summary = computed(() => {
  const n = props.proposals.length
  return `${n} new bot${n > 1 ? 's' : ''}` + (teamCount.value ? ` in ${teamCount.value} team${teamCount.value > 1 ? 's' : ''}` : '')
})
</script>

<template>
  <div class="card p-4 hv-pop">
    <div class="flex items-center gap-2 text-[12.5px]">
      <span class="w-2 h-2 rounded-full bg-warn animate-pulse" />
      <span class="font-medium">{{ summary }}</span>
      <span class="text-muted">· click one to see what it'll do</span>
    </div>

    <div class="mt-3 space-y-3">
      <div v-for="g in groups" :key="g.team ?? '-'">
        <div v-if="g.team" class="text-[10.5px] font-semibold uppercase tracking-wider text-muted mb-1.5">{{ g.team }}</div>
        <div class="flex flex-wrap gap-2">
          <button v-for="a in g.list" :key="a.id" class="tile" :class="{ on: open === a.id }" :title="a.extra?.role" @click="open = open === a.id ? null : a.id">
            <BotAvatar :name="a.bot" :color="a.extra?.color" :look="a.extra?.character" :size="52" :halo="false" :mood="open === a.id ? 'happy' : 'idle'" />
            <span class="text-[12px] font-medium leading-tight text-center line-clamp-2">{{ a.bot }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- details of the one you clicked -->
    <Transition name="drop">
      <div v-if="selected" :key="selected.id" class="mt-3 rounded-xl border border-line bg-panel-2 p-3">
        <div class="flex items-start gap-3">
          <div class="min-w-0 flex-1">
            <div class="text-[13px] font-semibold">{{ selected.extra?.avatar }} {{ selected.bot }}</div>
            <div class="text-[12px] text-fg-2">{{ selected.extra?.role }}</div>
            <div class="mt-1 flex flex-wrap gap-1.5">
              <span class="chip !text-[10.5px]">◆ {{ selected.extra?.model ?? 'sonnet' }}</span>
              <span v-if="selected.extra?.team" class="chip !text-[10.5px]">👥 {{ selected.extra.team }}</span>
            </div>
          </div>
          <button class="btn !py-0.5 text-[12px]" :disabled="busy" @click="resolve([selected], true)">✓ Approve</button>
          <button class="btn btn-ghost btn-danger !py-0.5 text-[12px]" :disabled="busy" @click="resolve([selected], false)">Skip</button>
        </div>
        <div class="mt-2 max-h-56 overflow-y-auto text-[12.5px] border-t border-line pt-2">
          <MarkdownView :source="selected.body" />
        </div>
      </div>
    </Transition>

    <div v-if="err" class="mt-2 text-bad text-[12px]">{{ err }}</div>
    <button class="btn btn-primary w-full mt-4 !py-2.5 text-[13.5px] font-semibold justify-center" :disabled="busy" @click="resolve(proposals, true)">
      {{ busy ? 'Creating…' : proposals.length > 1 ? `✓ Approve all ${proposals.length}` : `✓ Create ${proposals[0]?.bot}` }}
    </button>
    <div class="mt-1.5 text-center">
      <button class="text-[11.5px] text-muted hover:text-bad" :disabled="busy" @click="resolve(proposals, false)">Deny all</button>
    </div>
  </div>
</template>

<style scoped>
.tile { width: 92px; padding: 8px 4px 7px; border-radius: 14px; border: 1px solid var(--hv-line); background: var(--hv-panel-2);
  display: flex; flex-direction: column; align-items: center; gap: 4px; transition: border-color .15s, background .15s, transform .15s; }
.tile:hover { border-color: var(--hv-line-2); transform: translateY(-1px); }
.tile.on { border-color: color-mix(in srgb, var(--hv-accent) 60%, transparent); background: color-mix(in srgb, var(--hv-accent) 8%, var(--hv-panel-2)); }
.drop-enter-active { transition: opacity .2s, transform .2s; }
.drop-enter-from { opacity: 0; transform: translateY(-4px); }
</style>
