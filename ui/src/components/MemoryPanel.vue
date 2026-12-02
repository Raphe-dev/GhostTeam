<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { api } from '@/lib/api'
import MarkdownView from './MarkdownView.vue'
import { useHive } from '@/stores/hive'

const props = defineProps<{ bot: string }>()
const hive = useHive()
const team = computed(() => hive.teamOf(props.bot))
// 'TEAM' is the team's shared MEMORY.md (Teams/<id>/MEMORY.md)
const files = computed(() => (team.value ? ['MEMORY.md', 'TEAM', 'CLAUDE.md', 'Bot.md'] : ['MEMORY.md', 'CLAUDE.md', 'Bot.md']))
const file = ref('MEMORY.md')
const path = computed(() => (file.value === 'TEAM' && team.value ? `Teams/${team.value.id}/MEMORY.md` : `Bots/${props.bot}/${file.value}`))
watch(team, t => { if (!t && file.value === 'TEAM') file.value = 'MEMORY.md' })
const content = ref('')
const editing = ref(false)
const draft = ref('')
const saved = ref(false)

async function load() {
  content.value = await api.readFile(path.value).catch(() => '')
}
watch([() => props.bot, path, () => hive.vaultTick], () => { if (!editing.value) load() }, { immediate: true })
function edit() { draft.value = content.value; editing.value = true }
async function save() {
  await api.writeFile(path.value, draft.value)
  content.value = draft.value; editing.value = false; saved.value = true
  setTimeout(() => (saved.value = false), 1500)
}
</script>

<template>
  <div class="h-full flex flex-col">
    <div class="flex items-center gap-1 px-3 py-2 border-b border-line">
      <button v-for="f in files" :key="f" class="btn !py-0.5 !px-2 text-[11.5px]" :class="file === f ? '' : 'btn-ghost'" @click="file = f; editing = false">{{ f === 'TEAM' ? `${team!.name} team` : f }}</button>
      <div class="flex-1" />
      <span v-if="saved" class="text-ok text-[11px]">Saved ✓</span>
      <button v-if="!editing" class="btn btn-ghost !py-0.5 text-[11.5px]" @click="edit">Edit</button>
      <template v-else>
        <button class="btn btn-ghost !py-0.5 text-[11.5px]" @click="editing = false">Cancel</button>
        <button class="btn btn-primary !py-0.5 text-[11.5px]" @click="save">Save</button>
      </template>
    </div>
    <textarea v-if="editing" v-model="draft" class="flex-1 p-4 bg-bg font-mono text-[12px] leading-relaxed outline-none resize-none selectable" />
    <div v-else class="flex-1 overflow-y-auto p-4">
      <MarkdownView v-if="content" :source="content" />
      <div v-else class="text-muted text-[12.5px]">Empty. The bot writes here as it learns.</div>
    </div>
    <div class="px-3 py-2 border-t border-line text-[11px] text-muted">
      <template v-if="file === 'TEAM'">Shared by everyone on the {{ team?.name }} team ({{ hive.bots.filter(b => b.profile.team === team?.id).map(b => b.profile.name).join(', ') }}), loaded in each of their sessions.</template>
      <template v-else>Memory is plain Markdown in your vault — the bot loads CLAUDE.md (which imports MEMORY.md) every session.</template>
    </div>
  </div>
</template>
