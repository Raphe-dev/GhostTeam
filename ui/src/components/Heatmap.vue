<script setup lang="ts">
import { computed, ref } from 'vue'
const props = defineProps<{ data: Record<string, number>; weeks?: number; label?: string }>()
const hover = ref<{ d: string; v: number } | null>(null)
const cells = computed(() => {
  const weeks = props.weeks ?? 26
  const end = new Date(); end.setHours(0, 0, 0, 0)
  const start = new Date(end); start.setDate(end.getDate() - (weeks * 7 - 1) - end.getDay())
  const out: { d: string; v: number; w: number; dow: number }[] = []
  for (let i = 0, d = new Date(start); d <= end; i++, d.setDate(d.getDate() + 1)) {
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
    out.push({ d: key, v: props.data[key] ?? 0, w: Math.floor(i / 7), dow: d.getDay() })
  }
  return out
})
const max = computed(() => Math.max(1, ...cells.value.map(c => c.v)))
const level = (v: number) => (v === 0 ? 0 : Math.min(4, Math.ceil((v / max.value) * 4)))
const COLORS = ['var(--hv-panel-2)', '#c678dd40', '#c678dd80', '#c678ddbb', '#d7a0e6']
const nWeeks = computed(() => Math.max(...cells.value.map(c => c.w)) + 1)
</script>

<template>
  <div class="relative">
    <svg :viewBox="`0 0 ${nWeeks * 14} ${7 * 14}`" class="w-full">
      <rect v-for="c in cells" :key="c.d" :x="c.w * 14" :y="c.dow * 14" width="11" height="11" rx="2.5" :fill="COLORS[level(c.v)]"
            class="transition-[fill] hover:stroke-[var(--hv-fg)]" stroke-width="1" @mouseenter="hover = c" @mouseleave="hover = null" />
    </svg>
    <div class="flex items-center justify-between mt-2 text-[11px] text-muted">
      <span>{{ hover ? `${hover.d} · ${hover.v} ${label ?? ''}` : `Last ${weeks ?? 26} weeks` }}</span>
      <span class="flex items-center gap-1">Less <span v-for="c in COLORS" :key="c" class="w-2.5 h-2.5 rounded-[3px] inline-block" :style="{ background: c }" /> More</span>
    </div>
  </div>
</template>
