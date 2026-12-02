<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { api, type Schedule } from '@/lib/api'
import { useHive } from '@/stores/hive'

const props = defineProps<{ bot?: string }>()
const emit = defineEmits<{ (e: 'use', text: string): void }>()
const hive = useHive()
const all = ref<Schedule[]>([])
const creating = ref(false)
const copied = ref('')
const form = reactive({ bot: props.bot ?? '', title: '', cron: 'every weekday at 8:00', kind: 'loop', prompt: '' })

async function load() { all.value = await api.listSchedules().catch(() => []) }
onMounted(load)
watch(() => hive.vaultTick, load)

const botName = (s: Schedule) => String(s.meta?.bot ?? '').replace(/\[\[|\]\]/g, '')
const list = computed(() => all.value.filter(s => !props.bot || botName(s) === props.bot))

function promptOf(s: Schedule) {
  return s.body.match(/```text\n([\s\S]*?)```/)?.[1]?.trim() ?? s.body.trim()
}
function loopInterval(c: string) {
  const m = c.match(/(\d+)\s*(m|min|h|hour|d|day)/i)
  if (m) return `${m[1]}${m[2][0].toLowerCase()}`
  if (/hour/i.test(c)) return '1h'
  return '1d'
}
async function copy(text: string, key: string) {
  await navigator.clipboard.writeText(text)
  copied.value = key
  setTimeout(() => (copied.value = ''), 1500)
}
async function create() {
  if (!form.title.trim() || !form.bot) return
  await api.createSchedule(form.bot, form.title, form.cron, form.kind, form.prompt)
  creating.value = false
  form.title = ''; form.prompt = ''
  load()
}
const kinds = [
  { id: 'loop', label: '/loop', desc: 'Inside the running session · expires after ~7 days' },
  { id: 'local', label: 'Desktop task', desc: 'Claude Desktop runs it on this machine' },
  { id: 'cloud', label: '/schedule', desc: 'Anthropic cloud · runs with your laptop closed (≥1h)' },
]
</script>

<template>
  <div class="h-full overflow-y-auto p-3 space-y-3">
    <div class="flex items-center">
      <div class="text-[12px] text-muted flex-1">Schedules run in Claude Code itself — GhostTeam organises them and notifies you when reports land.</div>
      <button class="btn !py-1" @click="creating = !creating">{{ creating ? 'Cancel' : '+ New' }}</button>
    </div>

    <div v-if="creating" class="card p-3 space-y-2 hv-pop">
      <select v-if="!bot" v-model="form.bot" class="input"><option v-for="b in hive.bots" :key="b.id" :value="b.id">{{ b.profile.avatar }} {{ b.profile.name }}</option></select>
      <input v-model="form.title" class="input" placeholder="Title — e.g. Morning brief" />
      <input v-model="form.cron" class="input" placeholder="Cadence — cron or plain English" />
      <div class="grid grid-cols-3 gap-1.5">
        <button v-for="k in kinds" :key="k.id" class="text-left p-2 rounded-lg border text-[11.5px]" :class="form.kind === k.id ? 'border-accent bg-accent/5' : 'border-line'" @click="form.kind = k.id">
          <div class="font-medium">{{ k.label }}</div><div class="text-muted text-[10.5px] leading-snug mt-0.5">{{ k.desc }}</div>
        </button>
      </div>
      <textarea v-model="form.prompt" rows="4" class="input resize-y" placeholder="What should the bot do each run?" />
      <button class="btn btn-primary w-full justify-center" :disabled="!form.title.trim()" @click="create">Create schedule record</button>
    </div>

    <div v-if="!list.length && !creating" class="py-8 text-center text-muted text-[12.5px]"><div class="text-2xl mb-1">⏰</div>No schedules yet.</div>

    <div v-for="s in list" :key="s.path" class="card p-3 hv-enter">
      <div class="flex items-center gap-2">
        <span>{{ s.source === 'desktop' ? '🖥️' : s.meta?.kind === 'cloud' ? '☁️' : s.meta?.kind === 'loop' ? '🔁' : '⏰' }}</span>
        <span class="font-medium text-[13px] truncate flex-1">{{ s.meta?.title ?? s.meta?.name ?? s.id }}</span>
        <span class="chip">{{ s.source === 'desktop' ? 'Desktop' : s.meta?.status ?? 'draft' }}</span>
      </div>
      <div class="text-[11.5px] text-muted mt-1">{{ s.meta?.cron ?? s.meta?.description ?? '' }}<span v-if="!bot && botName(s)"> · {{ botName(s) }}</span></div>
      <div v-if="s.source === 'vault'" class="mt-2.5 flex flex-wrap gap-1.5">
        <template v-if="s.meta?.kind === 'loop'">
          <button class="btn !py-0.5 text-[11.5px]" @click="emit('use', `/loop ${loopInterval(s.meta.cron ?? '')} ${promptOf(s)}`)">Put /loop in composer</button>
        </template>
        <template v-else-if="s.meta?.kind === 'cloud'">
          <button class="btn !py-0.5 text-[11.5px]" @click="emit('use', `/schedule ${s.meta.cron}: ${promptOf(s)}`)">Put /schedule in composer</button>
        </template>
        <template v-else>
          <button class="btn !py-0.5 text-[11.5px]" @click="copy(promptOf(s), s.path)">{{ copied === s.path ? 'Copied ✓' : 'Copy prompt for Claude Desktop' }}</button>
        </template>
        <button class="btn btn-ghost !py-0.5 text-[11.5px]" @click="$router.push({ name: 'vault', query: { file: s.path } })">Open record</button>
      </div>
    </div>
  </div>
</template>
