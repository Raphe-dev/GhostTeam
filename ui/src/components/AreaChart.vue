<script setup lang="ts">
import { computed, ref } from 'vue'
import { compact } from '@/lib/format'

const props = defineProps<{ labels: string[]; series: { name: string; color: string; values: number[] }[]; height?: number; format?: (n: number) => string }>()
const W = 800
const H = computed(() => props.height ?? 220)
const PAD = { l: 44, r: 12, t: 12, b: 24 }
const hoverX = ref<number | null>(null)
const focus = ref<string | null>(null)
const fmt = (n: number) => (props.format ?? compact)(n)

const stacks = computed(() => {
  const n = props.labels.length
  const base = new Array(n).fill(0)
  return props.series.map(s => {
    const lo = base.slice()
    const hi = base.map((b, i) => b + (s.values[i] ?? 0))
    for (let i = 0; i < n; i++) base[i] = hi[i]
    return { ...s, lo, hi }
  })
})
const max = computed(() => Math.max(1, ...(stacks.value.at(-1)?.hi ?? [1])))
const x = (i: number) => PAD.l + (props.labels.length <= 1 ? 0 : (i / (props.labels.length - 1)) * (W - PAD.l - PAD.r))
const y = (v: number) => PAD.t + (1 - v / max.value) * (H.value - PAD.t - PAD.b)

function smooth(pts: [number, number][]) {
  if (!pts.length) return ''
  let d = `M${pts[0][0]},${pts[0][1]}`
  for (let i = 1; i < pts.length; i++) {
    const [x0, y0] = pts[i - 1], [x1, y1] = pts[i]
    const cx = (x0 + x1) / 2
    d += ` C${cx},${y0} ${cx},${y1} ${x1},${y1}`
  }
  return d
}
function area(s: { lo: number[]; hi: number[] }) {
  const top = s.hi.map((v, i) => [x(i), y(v)] as [number, number])
  const bot = s.lo.map((v, i) => [x(i), y(v)] as [number, number]).reverse()
  return `${smooth(top)} ${smooth(bot).replace(/^M/, 'L')} Z`
}
const ticks = computed(() => [0, 0.25, 0.5, 0.75, 1].map(f => f * max.value))
function onMove(e: MouseEvent) {
  const r = (e.currentTarget as SVGElement).getBoundingClientRect()
  const px = ((e.clientX - r.left) / r.width) * W
  const n = props.labels.length
  if (n < 1) return
  hoverX.value = Math.max(0, Math.min(n - 1, Math.round(((px - PAD.l) / (W - PAD.l - PAD.r)) * (n - 1))))
}
const labelEvery = computed(() => Math.max(1, Math.ceil(props.labels.length / 8)))
</script>

<template>
  <div class="relative">
    <svg :viewBox="`0 0 ${W} ${H}`" class="w-full" :style="{ height: H + 'px' }" preserveAspectRatio="none" @mousemove="onMove" @mouseleave="hoverX = null">
      <defs>
        <linearGradient v-for="s in series" :id="`ag-${s.name.replace(/\W/g, '')}`" :key="s.name" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" :stop-color="s.color" stop-opacity=".55" />
          <stop offset="1" :stop-color="s.color" stop-opacity=".04" />
        </linearGradient>
      </defs>
      <g v-for="t in ticks" :key="t">
        <line :x1="PAD.l" :x2="W - PAD.r" :y1="y(t)" :y2="y(t)" stroke="var(--hv-line)" stroke-dasharray="3 4" />
        <text :x="PAD.l - 8" :y="y(t) + 3" text-anchor="end" font-size="10" fill="var(--hv-muted)">{{ fmt(t) }}</text>
      </g>
      <g v-for="s in stacks" :key="s.name" class="transition-opacity duration-200" :opacity="focus && focus !== s.name ? 0.15 : 1">
        <path :d="area(s)" :fill="`url(#ag-${s.name.replace(/\W/g, '')})`" />
        <path :d="smooth(s.hi.map((v, i) => [x(i), y(v)]))" fill="none" :stroke="s.color" stroke-width="1.8" />
      </g>
      <template v-for="(l, i) in labels" :key="l">
        <text v-if="i % labelEvery === 0" :x="x(i)" :y="H - 6" text-anchor="middle" font-size="10" fill="var(--hv-muted)">{{ l.slice(5) }}</text>
      </template>
      <line v-if="hoverX !== null" :x1="x(hoverX)" :x2="x(hoverX)" :y1="PAD.t" :y2="H - PAD.b" stroke="var(--hv-line-2)" />
    </svg>
    <div v-if="hoverX !== null" class="absolute top-2 card glass px-3 py-2 text-[11.5px] pointer-events-none z-10"
         :style="{ left: `min(calc(${(x(hoverX) / W) * 100}% + 12px), calc(100% - 180px))` }">
      <div class="font-medium mb-1">{{ labels[hoverX] }}</div>
      <div v-for="s in series.slice().reverse()" :key="s.name" class="flex items-center gap-2">
        <span class="w-2 h-2 rounded-full" :style="{ background: s.color }" /><span class="text-fg-2">{{ s.name }}</span>
        <span class="ml-auto pl-3 tabular-nums">{{ fmt(s.values[hoverX] ?? 0) }}</span>
      </div>
    </div>
    <div class="flex flex-wrap gap-3 mt-2">
      <button v-for="s in series" :key="s.name" class="flex items-center gap-1.5 text-[11.5px] text-fg-2" @mouseenter="focus = s.name" @mouseleave="focus = null">
        <span class="w-2.5 h-2.5 rounded-sm" :style="{ background: s.color }" />{{ s.name }}
      </button>
    </div>
  </div>
</template>
