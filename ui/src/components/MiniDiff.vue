<script setup lang="ts">
import { computed } from 'vue'
// Inline diff for Edit / Write / MultiEdit tool calls.
const props = defineProps<{ input: any; name: string; max?: number }>()
const lines = computed(() => {
  const out: { t: '+' | '-' | ' ' | '@'; s: string }[] = []
  const add = (old: string, neu: string) => {
    if (out.length) out.push({ t: '@', s: '…' })
    for (const l of (old ?? '').split('\n')) if (old) out.push({ t: '-', s: l })
    for (const l of (neu ?? '').split('\n')) out.push({ t: '+', s: l })
  }
  const i = props.input ?? {}
  if (props.name === 'Write') add('', i.content ?? '')
  else if (props.name === 'MultiEdit') for (const e of i.edits ?? []) add(e.old_string, e.new_string)
  else add(i.old_string ?? '', i.new_string ?? '')
  return out
})
const shown = computed(() => lines.value.slice(0, props.max ?? 40))
const stats = computed(() => ({ add: lines.value.filter(l => l.t === '+').length, del: lines.value.filter(l => l.t === '-').length }))
defineExpose({ stats })
</script>

<template>
  <div class="font-mono text-[11.5px] leading-[1.55] overflow-x-auto selectable">
    <div v-for="(l, i) in shown" :key="i" class="px-3 whitespace-pre" :class="{
      'bg-[#98c37914] text-[#98c379]': l.t === '+', 'bg-[#e06c7514] text-[#e88a92]': l.t === '-', 'text-muted text-center': l.t === '@' }">
      <span class="inline-block w-3 opacity-60 select-none">{{ l.t === '@' ? '' : l.t }}</span>{{ l.s }}
    </div>
    <div v-if="lines.length > shown.length" class="px-3 py-1 text-muted">… {{ lines.length - shown.length }} more lines</div>
  </div>
</template>
