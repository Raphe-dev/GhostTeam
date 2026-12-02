<script setup lang="ts">
import { isDocFile } from '@/lib/files'
import { computed, ref } from 'vue'
import MiniDiff from './MiniDiff.vue'
import { prettyToolName, toolIcon, toolLabel } from '@/lib/transcript'

const props = defineProps<{ name: string; input: any; result?: { text: string; isError: boolean; raw?: any }; live?: boolean }>()
const emit = defineEmits<{ (e: 'open-diff', file: string): void; (e: 'open-file', file: string): void }>()
const isDoc = computed(() => !!props.input?.file_path && isDocFile(props.input.file_path))
const open = ref(false)
const isEdit = computed(() => ['Edit', 'Write', 'MultiEdit'].includes(props.name))
const label = computed(() => toolLabel(props.name, props.input))
const pending = computed(() => !props.result)
const output = computed(() => {
  const t = props.result?.text ?? ''
  return t.length > 6000 ? t.slice(0, 6000) + '\n…' : t
})
const editStats = computed(() => {
  const i = props.input ?? {}
  const count = (s?: string) => (s ? s.split('\n').length : 0)
  if (props.name === 'Write') return { add: count(i.content), del: 0 }
  if (props.name === 'MultiEdit') return (i.edits ?? []).reduce((a: any, e: any) => ({ add: a.add + count(e.new_string), del: a.del + count(e.old_string) }), { add: 0, del: 0 })
  return { add: count(i.new_string), del: count(i.old_string) }
})
const sources = computed(() => {
  if (props.name !== 'WebSearch' || !props.result) return []
  const urls = [...(props.result.text.matchAll(/https?:\/\/[^\s"')\]]+/g))].map(m => m[0])
  return [...new Set(urls)].slice(0, 8)
})
const todos = computed(() => (props.name === 'TodoWrite' ? props.input?.todos ?? [] : []))
</script>

<template>
  <div class="hv-enter rounded-xl border border-line bg-panel-2/60 overflow-hidden" :class="result?.isError ? 'border-bad/40' : ''">
    <button class="w-full flex items-center gap-2 px-3 py-2 text-left hover:bg-panel-2" @click="open = !open">
      <span class="w-5 text-center">{{ toolIcon(name) }}</span>
      <span class="font-medium text-[12.5px]">{{ prettyToolName(name) }}</span>
      <span class="truncate font-mono text-[11.5px] text-muted flex-1 min-w-0">{{ label }}</span>
      <span v-if="isEdit" class="text-[11px] font-mono"><span class="text-ok">+{{ editStats.add }}</span> <span class="text-bad">−{{ editStats.del }}</span></span>
      <span v-if="pending && live" class="hv-dots text-accent"><span /><span /><span /></span>
      <span v-else-if="result?.isError" class="text-bad text-[11px]">error</span>
      <span v-else-if="result" class="text-ok text-[11px]">✓</span>
      <svg class="text-muted transition-transform" :class="open ? 'rotate-90' : ''" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M9 6l6 6-6 6" /></svg>
    </button>

    <!-- Edits always show an inline mini-diff -->
    <div v-if="isEdit" class="border-t border-line py-1.5" :class="open ? '' : 'max-h-44 overflow-hidden relative'">
      <MiniDiff :name="name" :input="input" :max="open ? 400 : 12" />
      <div class="px-3 pt-1">
        <button v-if="isDoc" class="text-[11px] text-accent hover:underline" @click="emit('open-file', input.file_path)">Open in file browser →</button>
        <button v-else class="text-[11px] text-accent hover:underline" @click="emit('open-diff', input.file_path)">Open in diff panel →</button>
      </div>
    </div>

    <div v-if="todos.length" class="border-t border-line px-3 py-2 space-y-0.5">
      <div v-for="(t, i) in todos" :key="i" class="flex items-center gap-2 text-[12px]">
        <span :class="t.status === 'completed' ? 'text-ok' : t.status === 'in_progress' ? 'text-accent' : 'text-muted'">
          {{ t.status === 'completed' ? '✓' : t.status === 'in_progress' ? '◐' : '○' }}
        </span>
        <span :class="t.status === 'completed' ? 'line-through text-muted' : t.status === 'in_progress' ? 'hv-shimmer' : ''">{{ t.content }}</span>
      </div>
    </div>

    <div v-if="sources.length" class="border-t border-line px-3 py-2 flex flex-wrap gap-1.5">
      <span v-for="u in sources" :key="u" class="chip max-w-[240px] truncate">🔗 {{ u.replace(/^https?:\/\/(www\.)?/, '').split('/')[0] }}</span>
    </div>

    <div v-if="open && !isEdit" class="border-t border-line">
      <pre v-if="name === 'Bash'" class="px-3 pt-2 font-mono text-[11.5px] text-accent whitespace-pre-wrap selectable">$ {{ input.command }}</pre>
      <pre v-else class="px-3 pt-2 font-mono text-[11px] text-muted whitespace-pre-wrap selectable">{{ JSON.stringify(input, null, 2) }}</pre>
      <pre v-if="result" class="px-3 py-2 font-mono text-[11.5px] whitespace-pre-wrap max-h-80 overflow-auto selectable" :class="result.isError ? 'text-bad' : 'text-fg-2'">{{ output || '(no output)' }}</pre>
    </div>
  </div>
</template>
