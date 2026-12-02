<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/lib/api'
import MarkdownView from './MarkdownView.vue'
import { useHive } from '@/stores/hive'
import { ago } from '@/lib/format'
import { stripFrontmatter } from '@/lib/markdown'

const props = defineProps<{ bot?: string }>()
const hive = useHive()
const list = computed(() => hive.reports.filter(r => !props.bot || r.bot === props.bot))
const open = ref<string | null>(null)
const body = ref('')
async function show(path: string) {
  if (open.value === path) { open.value = null; return }
  open.value = path
  body.value = stripFrontmatter(await api.readFile(path).catch(() => '')).body
}
const statusTone: Record<string, string> = { done: 'text-ok', blocked: 'text-bad', 'needs-review': 'text-warn' }
</script>

<template>
  <div class="h-full overflow-y-auto">
    <div v-if="!list.length" class="p-6 text-center text-muted text-[12.5px]">
      <div class="text-2xl mb-1">📭</div>No reports yet. Bots write them to <span class="font-mono">Reports/</span> when they finish a task.
    </div>
    <div v-for="r in list" :key="r.path" class="border-b border-line">
      <button class="w-full text-left px-3 py-2.5 hover:bg-panel-2/60" @click="show(r.path)">
        <div class="flex items-center gap-2 text-[12px]">
          <span>{{ r.folder === 'Inbox' ? '📨' : '📄' }}</span>
          <span class="font-medium truncate flex-1">{{ r.name.replace(/\.md$/, '') }}</span>
          <span v-if="r.meta?.status" class="text-[10.5px]" :class="statusTone[r.meta.status] ?? 'text-muted'">{{ r.meta.status }}</span>
          <span class="text-[10.5px] text-muted">{{ ago(r.modified) }}</span>
        </div>
        <div v-if="r.meta?.summary" class="mt-0.5 text-[11.5px] text-fg-2 line-clamp-2">{{ r.meta.summary }}</div>
        <div v-if="!bot" class="mt-0.5 text-[10.5px] text-muted">{{ r.bot }}</div>
      </button>
      <div v-if="open === r.path" class="px-4 pb-4 hv-enter"><MarkdownView :source="body" /></div>
    </div>
  </div>
</template>
