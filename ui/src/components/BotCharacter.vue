<script setup lang="ts">
// A little animated co-worker. Eyes blink and follow your cursor; pose, face and gestures change with mood.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { pointer, trackPointer, type Look, type Mood } from '@/lib/character'

const props = withDefaults(defineProps<{ look: Look; color?: string; size?: number; mood?: Mood; still?: boolean; faceScale?: number }>(), {
  color: '#C678DD', size: 48, mood: 'idle', still: false,
})

const uid = `bc${Math.random().toString(36).slice(2, 9)}`
const root = ref<SVGSVGElement>()
const blink = ref(false)
const pupil = ref({ x: 0, y: 0 })
const poked = ref(false)

// ── geometry per body ──
const G = computed(() => ({
  round: { head: 'M50 24 A32 32 0 1 1 49.99 24 Z', top: 24, face: { x: 28, y: 42, w: 44, h: 28, r: 13 }, arms: [18.5, 81.5], armY: 62 },
  boxy: { head: 'M33 26 H67 Q82 26 82 41 V71 Q82 86 67 86 H33 Q18 86 18 71 V41 Q18 26 33 26 Z', top: 26, face: { x: 26, y: 38, w: 48, h: 32, r: 10 }, arms: [17.5, 82.5], armY: 62 },
  capsule: { head: 'M50 20 Q76 20 76 46 V64 Q76 90 50 90 Q24 90 24 64 V46 Q24 20 50 20 Z', top: 20, face: { x: 30, y: 38, w: 40, h: 30, r: 14 }, arms: [23.5, 76.5], armY: 63 },
  // puffy cloud: three lumps on top, one on each side, soft flat bottom
  cloud: { head: 'M27 86 Q15 86 15 75 Q15 66 21 62 C13 55 18 42 30 43 C29 33 37 27 43 30 C45 19 55 19 57 30 C63 27 71 33 70 43 C82 42 87 55 79 62 Q85 66 85 75 Q85 86 73 86 Z', top: 22, face: { x: 29, y: 46, w: 42, h: 26, r: 12 }, arms: [15.5, 84.5], armY: 67, shine: [39, 34], earY: 32 },
  dome: { head: 'M18 54 A32 32 0 0 1 82 54 V80 Q82 87 75 87 H25 Q18 87 18 80 Z', top: 22, face: { x: 26, y: 44, w: 48, h: 28, r: 11 }, arms: [17.5, 82.5], armY: 64 },
  ghost: { head: 'M21 52 A29 29 0 0 1 79 52 V83 Q74.5 90 69 84 Q64 78 59.5 84 Q55 90 50 84 Q45 78 40.5 84 Q36 90 31 84 Q26 78 21 84 Z', top: 23, face: { x: 28, y: 40, w: 44, h: 26, r: 13 }, arms: [20.5, 79.5], armY: 58 },
  hex: { head: 'M44 21 Q50 18 56 21 L79 34 Q84 37 84 43 V67 Q84 73 79 76 L56 89 Q50 92 44 89 L21 76 Q16 73 16 67 V43 Q16 37 21 34 Z', top: 20, face: { x: 26, y: 40, w: 48, h: 29, r: 9 }, arms: [16.5, 83.5], armY: 60 },
  tv: { head: 'M24 29 H76 Q87 29 87 40 V74 Q87 85 76 85 H24 Q13 85 13 74 V40 Q13 29 24 29 Z', top: 29, face: { x: 19, y: 36, w: 50, h: 42, r: 8 }, arms: [13.5, 86.5], armY: 64 },
  bean: { head: 'M46 20 C67 18 80 32 78 50 C77 62 84 74 74 83 C63 92 35 91 26 79 C18 68 22 54 23 43 C24 30 32 21 46 20 Z', top: 20, face: { x: 27, y: 37, w: 46, h: 28, r: 13 }, arms: [21.5, 80], armY: 62 },
  egg: { head: 'M50 15 C70 15 82 43 82 62 C82 80 68 90 50 90 C32 90 18 80 18 62 C18 43 30 15 50 15 Z', top: 15, face: { x: 27, y: 46, w: 46, h: 28, r: 13 }, arms: [18.5, 81.5], armY: 64 },
})[props.look.body])
const face = computed(() => G.value.face)
// ears sit lower on bodies whose top isn't round (the cloud's side lumps)
const earY = computed<number>(() => (G.value as any).earY ?? G.value.top)
// where the glossy highlight sits (most bodies: upper left of the head)
const shine = computed<[number, number]>(() => (G.value as any).shine ?? [38, G.value.top + 9])
const ey = computed(() => face.value.y + face.value.h * 0.46)
const ex = computed(() => [face.value.x + face.value.w * 0.31, face.value.x + face.value.w * 0.69])
const my = computed(() => face.value.y + face.value.h * 0.8)
const FACE_SCALE = 1.08
const faceT = computed(() => {
  if (props.look.body === 'tv') return undefined
  const cx = face.value.x + face.value.w / 2, cy = face.value.y + face.value.h / 2
  return `translate(${cx} ${cy}) scale(${props.faceScale ?? FACE_SCALE}) translate(${-cx} ${-cy})`
})

const eyeFill = computed(() => `color-mix(in srgb, ${props.color} 35%, #ffffff)`)
const light = computed(() => `color-mix(in srgb, ${props.color} 55%, #ffffff)`)
const dark = computed(() => `color-mix(in srgb, ${props.color} 70%, #000000)`)

function star(cx: number, cy: number, r: number) {
  let d = ''
  for (let i = 0; i < 10; i++) {
    const a = -Math.PI / 2 + (i * Math.PI) / 5, rr = i % 2 ? r * 0.45 : r
    d += `${i ? 'L' : 'M'}${(cx + Math.cos(a) * rr).toFixed(2)} ${(cy + Math.sin(a) * rr).toFixed(2)} `
  }
  return d + 'Z'
}
const SHINE = ['dots', 'oval', 'big', 'sleepy']

const eyesShape = computed<'open' | 'happy' | 'closed'>(() =>
  props.mood === 'happy' ? 'happy' : props.mood === 'sleep' ? 'closed' : 'open')

// ── life: blinking, glancing, following the cursor ──
let blinkT = 0, glanceT = 0
function scheduleBlink() {
  blinkT = window.setTimeout(() => {
    if (eyesShape.value === 'open') {
      blink.value = true
      setTimeout(() => (blink.value = false), 110)
      if (Math.random() < 0.25) setTimeout(() => { blink.value = true; setTimeout(() => (blink.value = false), 100) }, 260)
    }
    scheduleBlink()
  }, 1800 + Math.random() * 3800)
}
function scheduleGlance() {
  glanceT = window.setTimeout(() => {
    if (performance.now() - pointer.t > 2500 && props.mood === 'idle') {
      const opts = [{ x: -2.2, y: 0 }, { x: 2.2, y: 0 }, { x: 0, y: 0 }, { x: 1.5, y: -1.5 }, { x: -1.5, y: 1 }]
      pupil.value = opts[Math.floor(Math.random() * opts.length)]
    }
    scheduleGlance()
  }, 1400 + Math.random() * 2600)
}
const follows = computed(() => !props.still && ['idle', 'alert', 'happy', 'wake'].includes(props.mood))
watch(() => pointer.t, () => {
  if (!follows.value || !root.value) return
  const r = root.value.getBoundingClientRect()
  const cx = r.left + r.width / 2, cy = r.top + r.height * 0.55
  const dx = pointer.x - cx, dy = pointer.y - cy
  const d = Math.hypot(dx, dy)
  if (d > 700 || d < 1) return
  const k = Math.min(1, d / 120) * 2.6
  pupil.value = { x: (dx / d) * k, y: (dy / d) * k * 0.8 }
})
watch(() => props.mood, m => {
  if (m === 'think') pupil.value = { x: 1.8, y: -2 }
  else if (m === 'work' || m === 'sleep') pupil.value = { x: 0, y: 0.6 }
})

onMounted(() => {
  if (props.still) return
  trackPointer()
  scheduleBlink()
  scheduleGlance()
})
onBeforeUnmount(() => { clearTimeout(blinkT); clearTimeout(glanceT) })

function poke() {
  if (props.still || poked.value) return
  poked.value = true
  setTimeout(() => (poked.value = false), 650)
}
defineExpose({ poke })
</script>

<template>
  <svg
    ref="root" :width="size" :height="size" viewBox="0 0 100 100" class="bc" :class="[`m-${mood}`, { still, poked }]"
    :style="{ '--c': color }" overflow="visible" @mouseenter="poke"
  >
    <defs>
      <linearGradient :id="`${uid}-g`" x1="0.2" y1="0" x2="0.8" y2="1">
        <stop offset="0" :stop-color="light" />
        <stop offset="0.55" :stop-color="color" />
        <stop offset="1" :stop-color="dark" />
      </linearGradient>
      <radialGradient :id="`${uid}-glow`">
        <stop offset="0" :stop-color="color" stop-opacity=".55" />
        <stop offset="1" :stop-color="color" stop-opacity="0" />
      </radialGradient>
    </defs>

    <!-- ground shadow -->
    <ellipse class="shadow" cx="50" cy="95" rx="22" ry="3.2" fill="#000" opacity=".22" />

    <g class="bob">
      <g class="body">
        <!-- accessories behind the head -->
        <g v-if="look.accessory === 'ears'">
          <path :d="`M28 ${earY + 10} L24 ${earY - 8} L42 ${earY + 2} Z`" :fill="`url(#${uid}-g)`" class="ear-l" />
          <path :d="`M72 ${earY + 10} L76 ${earY - 8} L58 ${earY + 2} Z`" :fill="`url(#${uid}-g)`" class="ear-r" />
          <path :d="`M29 ${earY + 6} L27.5 ${earY - 2} L36 ${earY + 3} Z`" fill="#e06c75" opacity=".55" />
          <path :d="`M71 ${earY + 6} L72.5 ${earY - 2} L64 ${earY + 3} Z`" fill="#e06c75" opacity=".55" />
        </g>
        <g v-else-if="look.accessory === 'antenna'" class="antenna">
          <line x1="50" :y1="G.top + 2" x2="50" :y2="G.top - 10" :stroke="dark" stroke-width="2.6" stroke-linecap="round" />
          <circle cx="50" :cy="G.top - 13" r="7" :fill="`url(#${uid}-glow)`" class="halo" />
          <circle cx="50" :cy="G.top - 13" r="3.8" :fill="light" class="bulb" />
        </g>
        <g v-else-if="look.accessory === 'twin'" class="antenna">
          <line x1="42" :y1="G.top + 3" x2="36" :y2="G.top - 8" :stroke="dark" stroke-width="2.4" stroke-linecap="round" />
          <line x1="58" :y1="G.top + 3" x2="64" :y2="G.top - 8" :stroke="dark" stroke-width="2.4" stroke-linecap="round" />
          <circle cx="35" :cy="G.top - 10" r="3.2" :fill="light" class="bulb" />
          <circle cx="65" :cy="G.top - 10" r="3.2" :fill="light" class="bulb b2" />
        </g>
        <g v-else-if="look.accessory === 'sprout'" class="sprout">
          <path :d="`M50 ${G.top + 2} Q49 ${G.top - 6} 52 ${G.top - 12}`" stroke="#7fae5f" stroke-width="2.4" fill="none" stroke-linecap="round" />
          <path :d="`M52 ${G.top - 11} Q61 ${G.top - 20} 67 ${G.top - 12} Q59 ${G.top - 7} 52 ${G.top - 11} Z`" fill="#98c379" class="leaf-r" />
          <path :d="`M51 ${G.top - 8} Q42 ${G.top - 16} 36 ${G.top - 9} Q44 ${G.top - 4} 51 ${G.top - 8} Z`" fill="#a9d18e" class="leaf-l" />
        </g>

        <!-- arms -->
        <g v-if="!still || size >= 40">
          <rect class="arm arm-l" :x="G.arms[0] - 3.5" :y="G.armY" width="7" height="15" rx="3.5" :fill="dark" />
          <rect class="arm arm-r" :x="G.arms[1] - 3.5" :y="G.armY" width="7" height="15" rx="3.5" :fill="dark" />
        </g>

        <!-- head -->
        <path :d="G.head" :fill="`url(#${uid}-g)`" :stroke="dark" stroke-width="1.2" stroke-opacity=".5" />
        <ellipse :cx="shine[0]" :cy="shine[1]" :rx="G.shine ? 7 : 10" :ry="G.shine ? 3.4 : 4.5" fill="#fff" opacity=".22" :transform="G.shine ? `rotate(-14 ${shine[0]} ${shine[1]})` : 'rotate(-18 38 30)'" />

        <!-- headset band over the head -->
        <g v-if="look.accessory === 'headset'">
          <path :d="`M${G.arms[0] + 7} ${face.y + 8} Q50 ${G.top - 14} ${G.arms[1] - 7} ${face.y + 8}`" fill="none" stroke="#3a404b" stroke-width="3.2" stroke-linecap="round" />
          <rect :x="G.arms[0] + 2" :y="face.y + 4" width="9" height="15" rx="4" fill="#3a404b" />
          <rect :x="G.arms[1] - 11" :y="face.y + 4" width="9" height="15" rx="4" fill="#3a404b" />
          <path class="mic" :d="`M${G.arms[0] + 7} ${face.y + 17} Q${G.arms[0] + 9} ${my + 6} 42 ${my + 4}`" fill="none" stroke="#3a404b" stroke-width="2" stroke-linecap="round" />
          <circle class="mic" cx="42" :cy="my + 4" r="2.2" :fill="mood === 'work' || mood === 'think' ? '#98c379' : '#5c6370'" />
        </g>

        <g v-if="look.body === 'tv'">
          <circle cx="78" cy="47" r="3.4" :fill="dark" /><circle cx="78" cy="47" r="1.3" :fill="light" />
          <circle cx="78" cy="58" r="2.6" :fill="dark" />
          <rect x="74.5" y="66" width="7" height="2" rx="1" :fill="dark" /><rect x="74.5" y="70" width="7" height="2" rx="1" :fill="dark" />
        </g>
        <!-- face: screen, cheeks, eyes, mouth (a touch larger than the drawn box, except on TVs) -->
        <g :transform="faceT" style="transform-box: view-box; transform-origin: 0 0">
        <!-- face screen -->
        <rect :x="face.x" :y="face.y" :width="face.w" :height="face.h" :rx="face.r" fill="var(--hv-face, #1e2127)" />
        <rect :x="face.x + 2" :y="face.y + 1.5" :width="face.w - 4" :height="face.h * 0.35" :rx="face.r - 2" fill="#fff" opacity=".05" />

        <!-- cheeks -->
        <ellipse class="cheek" :cx="face.x + 6.5" :cy="ey + 6" rx="3.4" ry="1.9" fill="#e06c75" />
        <ellipse class="cheek" :cx="face.x + face.w - 6.5" :cy="ey + 6" rx="3.4" ry="1.9" fill="#e06c75" />

        <!-- eyes -->
        <g class="eyes" :class="{ blink }">
          <template v-if="eyesShape === 'open'">
            <rect v-if="look.eyes === 'visor'" :x="face.x + 5" :y="ey - 4.5" :width="face.w - 10" height="9" rx="4.5" :fill="color" opacity=".28" />
            <g class="pupils" :style="{ transform: `translate(${pupil.x}px, ${pupil.y}px)` }">
              <g v-for="(x, i) in ex" :key="i" class="eye">
                <circle v-if="look.eyes === 'dots'" :cx="x" :cy="ey" r="4.3" :fill="eyeFill" />
                <ellipse v-else-if="look.eyes === 'oval'" :cx="x" :cy="ey" rx="3.3" ry="5.3" :fill="eyeFill" />
                <rect v-else-if="look.eyes === 'pixel'" :x="x - 3.6" :y="ey - 3.6" width="7.2" height="7.2" rx="1.4" :fill="eyeFill" />
                <path v-else-if="look.eyes === 'line'" :d="`M${x - 4.4} ${ey + 1.8} Q${x} ${ey - 4.2} ${x + 4.4} ${ey + 1.8}`" :stroke="eyeFill" stroke-width="2.8" fill="none" stroke-linecap="round" />
                <path v-else-if="look.eyes === 'flat'" :d="`M${x - 4.2} ${ey} L${x + 4.2} ${ey}`" :stroke="eyeFill" stroke-width="3" stroke-linecap="round" />
                <g v-else-if="look.eyes === 'sleepy'">
                  <circle :cx="x" :cy="ey + 0.6" r="4.2" :fill="eyeFill" />
                  <path :d="`M${x - 5.5} ${ey - 5} H${x + 5.5} V${ey} Q${x} ${ey + 1.4} ${x - 5.5} ${ey} Z`" fill="var(--hv-face, #1e2127)" />
                  <path :d="`M${x - 4.6} ${ey + 0.1} Q${x} ${ey + 1.3} ${x + 4.6} ${ey + 0.1}`" :stroke="eyeFill" stroke-width="1.4" fill="none" stroke-linecap="round" />
                </g>
                <circle v-else-if="look.eyes === 'big'" :cx="x" :cy="ey" r="5.8" :fill="eyeFill" />
                <path v-else-if="look.eyes === 'heart'" :d="`M${x} ${ey + 4.2} C${x - 6.4} ${ey - 0.4} ${x - 3.6} ${ey - 6} ${x} ${ey - 2.4} C${x + 3.6} ${ey - 6} ${x + 6.4} ${ey - 0.4} ${x} ${ey + 4.2} Z`" fill="#e06c75" />
                <path v-else-if="look.eyes === 'star'" :d="star(x, ey, 5.2)" fill="#e5c07b" stroke="#e5c07b" stroke-width=".8" stroke-linejoin="round" />
                <circle v-else :cx="x" :cy="ey" r="3" :fill="eyeFill" />
                <circle v-if="SHINE.includes(look.eyes)" :cx="x - (look.eyes === 'big' ? 1.9 : 1.3)" :cy="ey - (look.eyes === 'big' ? 2.2 : 1.6) + (look.eyes === 'sleepy' ? 2 : 0)" :r="look.eyes === 'big' ? 1.9 : 1.25" fill="#fff" opacity=".9" />
                <circle v-if="look.eyes === 'big'" :cx="x + 2" :cy="ey + 2" r=".9" fill="#fff" opacity=".7" />
              </g>
            </g>
          </template>
          <template v-else-if="eyesShape === 'happy'">
            <path v-for="(x, i) in ex" :key="i" :d="`M${x - 4.2} ${ey + 1.5} Q${x} ${ey - 4.5} ${x + 4.2} ${ey + 1.5}`" :stroke="eyeFill" stroke-width="2.6" fill="none" stroke-linecap="round" />
          </template>
          <template v-else>
            <path v-for="(x, i) in ex" :key="i" :d="`M${x - 4} ${ey + 0.5} Q${x} ${ey + 3.5} ${x + 4} ${ey + 0.5}`" :stroke="eyeFill" stroke-width="2.2" fill="none" stroke-linecap="round" opacity=".75" />
          </template>
        </g>

        <!-- glasses (over the eyes) -->
        <g v-if="look.accessory === 'glasses'" fill="none" stroke="#d7dae0" stroke-width="1.6" opacity=".9">
          <circle :cx="ex[0]" :cy="ey" r="6.6" /><circle :cx="ex[1]" :cy="ey" r="6.6" />
          <path :d="`M${ex[0] + 6.6} ${ey - 1} Q50 ${ey - 3.5} ${ex[1] - 6.6} ${ey - 1}`" />
        </g>

        <!-- mouth -->
        <g class="mouth">
          <path v-if="mood === 'happy'" :d="`M44 ${my - 1.5} Q50 ${my + 5.5} 56 ${my - 1.5} Z`" :fill="eyeFill" />
          <ellipse v-else-if="mood === 'alert' || mood === 'wake'" cx="50" :cy="my" rx="2.2" ry="2.7" :fill="eyeFill" />
          <circle v-else-if="mood === 'think'" cx="53" :cy="my" r="1.6" :fill="eyeFill" />
          <path v-else-if="mood === 'work'" :d="`M46.5 ${my} L53.5 ${my}`" :stroke="eyeFill" stroke-width="2" stroke-linecap="round" />
          <path v-else-if="mood === 'sleep'" :d="`M47.5 ${my} Q50 ${my + 1.6} 52.5 ${my}`" :stroke="eyeFill" stroke-width="1.6" fill="none" stroke-linecap="round" opacity=".7" />
          <path v-else :d="`M45.5 ${my - 0.8} Q50 ${my + 3.2} 54.5 ${my - 0.8}`" :stroke="eyeFill" stroke-width="2" fill="none" stroke-linecap="round" />
        </g>
        </g>
      </g>

      <!-- mood bubbles -->
      <g v-if="!still || size >= 40" class="fx">
        <g v-if="mood === 'think'" class="thought">
          <circle cx="80" cy="22" r="2" fill="var(--hv-fg-2, #abb2bf)" class="t1" />
          <circle cx="86" cy="14" r="3" fill="var(--hv-fg-2, #abb2bf)" class="t2" />
          <circle cx="94" cy="4" r="4.2" fill="var(--hv-fg-2, #abb2bf)" class="t3" />
        </g>
        <g v-else-if="mood === 'alert'" class="bang">
          <circle cx="86" cy="12" r="9" fill="#e5c07b" />
          <rect x="84.6" y="6" width="2.8" height="7.5" rx="1.4" fill="#282c34" />
          <circle cx="86" cy="16.8" r="1.6" fill="#282c34" />
        </g>
        <g v-else-if="mood === 'sleep'" class="zzz" fill="var(--hv-muted, #7f848e)" font-weight="700" font-family="ui-sans-serif, system-ui">
          <text x="76" y="22" font-size="9" class="z1">z</text>
          <text x="84" y="12" font-size="12" class="z2">Z</text>
        </g>
        <g v-else-if="mood === 'happy'" class="sparkles">
          <path class="s1" d="M84 8 l1.6 4.4 4.4 1.6 -4.4 1.6 -1.6 4.4 -1.6 -4.4 -4.4 -1.6 4.4 -1.6 Z" fill="#e5c07b" />
          <path class="s2" d="M14 14 l1.1 3 3 1.1 -3 1.1 -1.1 3 -1.1 -3 -3 -1.1 3 -1.1 Z" fill="#61afef" />
          <path class="s3" d="M92 40 l.9 2.4 2.4 .9 -2.4 .9 -.9 2.4 -.9 -2.4 -2.4 -.9 2.4 -.9 Z" fill="#98c379" />
        </g>
        <g v-else-if="mood === 'work'" class="spark">
          <text x="80" y="18" font-size="11" font-family="ui-monospace, monospace" font-weight="700" :fill="light" class="code">&lt;/&gt;</text>
        </g>
      </g>
    </g>
  </svg>
</template>

<style scoped>
.bc { overflow: visible; display: block; flex: none; }
.bc * { transform-box: fill-box; }
.bob, .body { transform-origin: 50% 100%; }
.eyes, .eye { transform-origin: center; transition: transform .08s ease-in; }
.eyes.blink { transform: scaleY(.1); }
.pupils { transition: transform .35s cubic-bezier(.3, .7, .3, 1); transform-box: view-box; }
.cheek { opacity: .35; transition: opacity .3s; }
.bc:not(.still) .eye path[fill="#e5c07b"], .bc:not(.still) .eye path[fill="#e06c75"] { animation: bc-beat 1.6s ease-in-out infinite; transform-origin: center; transform-box: fill-box; }
.arm { transform-origin: 50% 15%; }
.ear-l { transform-origin: 70% 100%; } .ear-r { transform-origin: 30% 100%; }
.leaf-l, .leaf-r { transform-origin: 0% 100%; }
.still * { animation: none !important; }

/* idle: gentle float, ears twitch, leaves sway */
.m-idle .bob { animation: bc-float 3.2s ease-in-out infinite; }
.m-idle .shadow, .m-wake .shadow { animation: bc-shadow 3.2s ease-in-out infinite; transform-origin: center; }
.m-idle .bulb { animation: bc-pulse 3s ease-in-out infinite; }
.m-idle .ear-l { animation: bc-twitch 6s ease-in-out infinite; }
.m-idle .leaf-l, .m-idle .leaf-r { animation: bc-sway 4s ease-in-out infinite; }
.m-idle .arm-l { animation: bc-arm-sway 3.2s ease-in-out infinite; }
.m-idle .arm-r { animation: bc-arm-sway-r 3.2s ease-in-out infinite; }
.arm-l { transform: rotate(12deg); } .arm-r { transform: rotate(-12deg); }

/* think: slow head tilt, thought bubbles rise */
.m-think .body { animation: bc-tilt 3s ease-in-out infinite; }
.m-think .bob { animation: bc-float 3.6s ease-in-out infinite; }
.m-think .pupils { animation: bc-ponder 4s ease-in-out infinite; }
.m-think .bulb, .m-think .halo { animation: bc-pulse 1.4s ease-in-out infinite; }
.m-think .t1 { animation: bc-bubble 1.8s ease-in-out infinite; }
.m-think .t2 { animation: bc-bubble 1.8s ease-in-out .3s infinite; }
.m-think .t3 { animation: bc-bubble 1.8s ease-in-out .6s infinite; }
.m-think .arm-r { animation: bc-chin 3s ease-in-out infinite; }

/* work: focused eyes scanning, quick bounce, typing arms, blinking antenna */
.m-work .bob { animation: bc-bounce .9s ease-in-out infinite; }
.m-work .eye { transform: scaleY(.72); }
.m-work .pupils { animation: bc-scan 1.6s ease-in-out infinite; }
.m-work .arm-l { animation: bc-type .32s ease-in-out infinite; }
.m-work .arm-r { animation: bc-type .32s ease-in-out .16s infinite; }
.m-work .bulb { animation: bc-blink-fast .5s steps(2) infinite; }
.m-work .halo { animation: bc-pulse .8s ease-in-out infinite; }
.m-work .cheek { opacity: .5; }
.m-work .code { animation: bc-code 1.2s ease-in-out infinite; }

/* alert: hop, wave, exclamation */
.m-alert .bob { animation: bc-hop 1.1s cubic-bezier(.3, .6, .3, 1) infinite; }
.m-alert .eye { transform: scale(1.22); }
.m-alert .arm-r { animation: bc-wave .55s ease-in-out infinite alternate; }
.m-alert .bang { animation: bc-bang 1.1s ease-in-out infinite; transform-origin: center; }
.m-alert .ear-l, .m-alert .ear-r { animation: bc-twitch .6s ease-in-out infinite; }

/* happy: jumps, arms up, sparkles */
.m-happy .bob { animation: bc-jump .7s cubic-bezier(.3, .6, .3, 1) infinite; }
.m-happy .cheek { opacity: .75; }
.m-happy .arm-l { animation: bc-cheer-l .35s ease-in-out infinite alternate; }
.m-happy .arm-r { animation: bc-cheer-r .35s ease-in-out infinite alternate; }
.m-happy .s1 { animation: bc-twinkle 1s ease-in-out infinite; transform-origin: center; }
.m-happy .s2 { animation: bc-twinkle 1s ease-in-out .3s infinite; transform-origin: center; }
.m-happy .s3 { animation: bc-twinkle 1s ease-in-out .6s infinite; transform-origin: center; }

/* sleep: slow breathing, droopy, zzz */
.m-sleep .body { animation: bc-breathe 4s ease-in-out infinite; filter: saturate(.55) brightness(.85); }
.m-sleep .bob { transform: translateY(2px) rotate(-4deg); }
.m-sleep .bulb { opacity: .35; }
.m-sleep .z1 { animation: bc-z 3s ease-in-out infinite; }
.m-sleep .z2 { animation: bc-z 3s ease-in-out 1.5s infinite; }
.m-sleep .arm { transform: rotate(6deg); }

/* wake: stretch & blink awake */
.m-wake .body { animation: bc-stretch 1.6s ease-in-out infinite; }
.m-wake .eyes { animation: bc-wake-blink 1.6s ease-in-out infinite; }

/* hover poke: a happy wiggle */
.poked .body { animation: bc-wiggle .6s ease-in-out !important; }

@keyframes bc-beat { 0%, 100% { transform: scale(1); } 15% { transform: scale(1.18); } 30% { transform: scale(.96); } }
@keyframes bc-float { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-3px); } }
@keyframes bc-shadow { 0%, 100% { transform: scaleX(1); opacity: .22; } 50% { transform: scaleX(.86); opacity: .14; } }
@keyframes bc-bounce { 0%, 100% { transform: translateY(0) scaleY(1); } 45% { transform: translateY(-2.5px) scaleY(1.02); } 90% { transform: translateY(0) scaleY(.98); } }
@keyframes bc-hop { 0%, 60%, 100% { transform: translateY(0); } 25% { transform: translateY(-7px) rotate(-3deg); } 45% { transform: translateY(0) scaleY(.94); } }
@keyframes bc-jump { 0%, 100% { transform: translateY(0) scaleY(.95); } 40% { transform: translateY(-9px) scaleY(1.04); } }
@keyframes bc-tilt { 0%, 100% { transform: rotate(-5deg); } 50% { transform: rotate(4deg); } }
@keyframes bc-breathe { 0%, 100% { transform: scale(1, 1); } 50% { transform: scale(1.02, .975); } }
@keyframes bc-stretch { 0%, 100% { transform: scale(1, 1); } 30% { transform: scale(.96, 1.06); } 60% { transform: scale(1.03, .97); } }
@keyframes bc-wiggle { 0%, 100% { transform: rotate(0); } 20% { transform: rotate(-9deg); } 45% { transform: rotate(7deg); } 70% { transform: rotate(-4deg); } }
@keyframes bc-pulse { 0%, 100% { opacity: .55; } 50% { opacity: 1; } }
@keyframes bc-blink-fast { 0% { opacity: 1; } 100% { opacity: .25; } }
@keyframes bc-scan { 0%, 100% { transform: translate(-2.2px, .6px); } 50% { transform: translate(2.2px, .6px); } }
@keyframes bc-ponder { 0%, 100% { transform: translate(1.8px, -2px); } 50% { transform: translate(-1.2px, -2.4px); } }
@keyframes bc-type { 0%, 100% { transform: translateY(0) rotate(0); } 50% { transform: translateY(-3px) rotate(-8deg); } }
@keyframes bc-wave { from { transform: rotate(-150deg); } to { transform: rotate(-110deg); } }
@keyframes bc-chin { 0%, 100% { transform: rotate(-120deg); } 50% { transform: rotate(-128deg); } }
@keyframes bc-cheer-l { from { transform: rotate(140deg); } to { transform: rotate(165deg); } }
@keyframes bc-cheer-r { from { transform: rotate(-140deg); } to { transform: rotate(-165deg); } }
@keyframes bc-arm-sway { 0%, 100% { transform: rotate(14deg); } 50% { transform: rotate(6deg); } }
@keyframes bc-arm-sway-r { 0%, 100% { transform: rotate(-14deg); } 50% { transform: rotate(-6deg); } }
@keyframes bc-twitch { 0%, 92%, 100% { transform: rotate(0); } 95% { transform: rotate(-10deg); } }
@keyframes bc-sway { 0%, 100% { transform: rotate(-6deg); } 50% { transform: rotate(6deg); } }
@keyframes bc-bubble { 0%, 100% { opacity: .25; transform: translateY(0); } 50% { opacity: .95; transform: translateY(-1.5px); } }
@keyframes bc-bang { 0%, 100% { transform: scale(1) rotate(0); } 20% { transform: scale(1.18) rotate(-8deg); } 40% { transform: scale(1) rotate(6deg); } }
@keyframes bc-z { 0% { opacity: 0; transform: translate(0, 4px); } 30% { opacity: 1; } 100% { opacity: 0; transform: translate(6px, -10px); } }
@keyframes bc-twinkle { 0%, 100% { transform: scale(.4) rotate(0); opacity: .3; } 50% { transform: scale(1.15) rotate(45deg); opacity: 1; } }
@keyframes bc-code { 0%, 100% { opacity: .35; transform: translateY(1px); } 50% { opacity: 1; transform: translateY(-1px); } }
@keyframes bc-wake-blink { 0%, 30%, 36%, 100% { transform: scaleY(1); } 33% { transform: scaleY(.1); } }
</style>
