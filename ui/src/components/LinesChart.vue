<script setup lang="ts">
// Lines added (up, green) and removed (down, red) per day.
import { computed, ref } from 'vue'
import { compact } from '@/lib/format'

const props = defineProps<{ labels: string[]; added: number[]; removed: number[]; height?: number }>()
const W = 800
const H = computed(() => props.height ?? 200)
const PAD = { l: 44, r: 8, t: 10, b: 22 }
const hover = ref<number | null>(null)

const maxUp = computed(() => Math.max(1, ...props.added))
const maxDown = computed(() => Math.max(1, ...props.removed))
// share the vertical space in proportion to each side, but keep at least 25% for the smaller one
const split = computed(() => {
  const up = maxUp.value / (maxUp.value + maxDown.value)
  return Math.min(0.75, Math.max(0.25, up))
})
const inner = computed(() => H.value - PAD.t - PAD.b)
const zero = computed(() => PAD.t + inner.value * split.value)
const scale = computed(() => Math.max(maxUp.value / split.value, maxDown.value / (1 - split.value)) / inner.value)
const n = computed(() => props.labels.length)
const slot = computed(() => (W - PAD.l - PAD.r) / Math.max(1, n.value))
const bw = computed(() => Math.max(1.5, Math.min(14, slot.value * 0.62)))
const cx = (i: number) => PAD.l + slot.value * (i + 0.5)
const hUp = (v: number) => (v ? Math.max(1.5, v / scale.value) : 0)
const labelEvery = computed(() => Math.max(1, Math.ceil(n.value / 8)))
const short = (l: string) => l.slice(5).replace('-', '/')

function onMove(e: MouseEvent) {
  const r = (e.currentTarget as SVGElement).getBoundingClientRect()
  const px = ((e.clientX - r.left) / r.width) * W
  const i = Math.floor((px - PAD.l) / slot.value)
  hover.value = i >= 0 && i < n.value ? i : null
}
</script>

<template>
  <div class="relative">
    <svg :viewBox="`0 0 ${W} ${H}`" class="w-full" :style="{ height: H + 'px' }" preserveAspectRatio="none" @mousemove="onMove" @mouseleave="hover = null">
      <line :x1="PAD.l" :x2="W - PAD.r" :y1="PAD.t" :y2="PAD.t" stroke="var(--hv-line)" stroke-dasharray="3 4" />
      <line :x1="PAD.l" :x2="W - PAD.r" :y1="H - PAD.b" :y2="H - PAD.b" stroke="var(--hv-line)" stroke-dasharray="3 4" />
      <rect v-if="hover != null" :x="cx(hover) - slot / 2" :y="PAD.t" :width="slot" :height="inner" fill="var(--hv-panel-2)" opacity=".7" />
      <template v-for="(l, i) in labels" :key="l">
        <rect v-if="added[i]" :x="cx(i) - bw / 2" :y="zero - hUp(added[i])" :width="bw" :height="hUp(added[i])" rx="1.5" fill="#98c379" :opacity="hover == null || hover === i ? 0.9 : 0.45" />
        <rect v-if="removed[i]" :x="cx(i) - bw / 2" :y="zero" :width="bw" :height="hUp(removed[i])" rx="1.5" fill="#e06c75" :opacity="hover == null || hover === i ? 0.85 : 0.4" />
      </template>
      <line :x1="PAD.l" :x2="W - PAD.r" :y1="zero" :y2="zero" stroke="var(--hv-muted)" stroke-opacity=".5" />
    </svg>
    <!-- axis labels in HTML so they don't stretch with the svg -->
    <div class="absolute left-0 text-[10px] text-muted tabular-nums" :style="{ top: PAD.t - 6 + 'px' }">+{{ compact(maxUp) }}</div>
    <div class="absolute left-0 text-[10px] text-muted" :style="{ top: zero - 6 + 'px' }">0</div>
    <div class="absolute left-0 text-[10px] text-muted tabular-nums" :style="{ top: H - PAD.b - 6 + 'px' }">−{{ compact(maxDown) }}</div>
    <div class="relative h-4 text-[10px] text-muted">
      <template v-for="(l, i) in labels" :key="l">
        <span v-if="i % labelEvery === 0" class="absolute -translate-x-1/2" :style="{ left: (cx(i) / W) * 100 + '%' }">{{ short(l) }}</span>
      </template>
    </div>
    <div v-if="hover != null" class="absolute top-0 card glass px-2.5 py-1.5 text-[11.5px] pointer-events-none whitespace-nowrap -translate-x-1/2" :style="{ left: Math.min(88, Math.max(12, (cx(hover) / W) * 100)) + '%' }">
      <div class="text-muted text-[10.5px]">{{ labels[hover] }}</div>
      <span class="text-ok">+{{ added[hover].toLocaleString() }}</span> <span class="text-bad">−{{ removed[hover].toLocaleString() }}</span>
    </div>
    <div class="mt-1 flex gap-4 text-[11px] text-muted">
      <span class="flex items-center gap-1.5"><i class="w-2 h-2 rounded-sm bg-[#98c379]" /> Added</span>
      <span class="flex items-center gap-1.5"><i class="w-2 h-2 rounded-sm bg-[#e06c75]" /> Removed</span>
    </div>
  </div>
</template>
