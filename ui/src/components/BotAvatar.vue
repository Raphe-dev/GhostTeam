<script setup lang="ts">
// A bot's face everywhere in the app. Pass `bot` (id) to wire look, colour and live mood from the store,
// or pass look/colour/status directly (previews, starters, Claude Code history).
import { computed } from 'vue'
import BotCharacter from './BotCharacter.vue'
import { useHive } from '@/stores/hive'
import { moodFor, normalizeLook, type Look, type Mood } from '@/lib/character'

const props = defineProps<{
  bot?: string
  avatar?: string
  color?: string
  name?: string
  size?: number
  status?: string
  look?: Partial<Look> | null
  mood?: Mood
  still?: boolean
  halo?: boolean
}>()
const hive = useHive()
const b = computed(() => (props.bot ? hive.botById(props.bot) : undefined))
const color = computed(() => props.color || b.value?.profile.color || '#C678DD')
const look = computed(() => normalizeLook(props.look ?? (b.value?.profile as any)?.character, b.value?.profile.name ?? props.name ?? props.avatar ?? 'bot'))
const status = computed(() => props.status ?? (props.bot ? hive.shownStatus(props.bot) : 'idle'))
const mood = computed<Mood>(() => props.mood ?? (props.still ? 'idle' : moodFor(status.value, props.bot ? hive.statuses[props.bot]?.tool : null, props.bot ? hive.celebrating[props.bot] : false)))
const s = computed(() => props.size ?? 36)
</script>

<template>
  <div class="av" :class="[status, { halo: halo !== false }]" :style="{ width: s + 'px', height: s + 'px', '--c': color }">
    <div class="aura" />
    <BotCharacter :look="look" :color="color" :size="s" :mood="mood" :still="still" />
  </div>
</template>

<style scoped>
.av { position: relative; flex: none; isolation: isolate; }
.aura { position: absolute; inset: 8%; border-radius: 50%; z-index: -1; opacity: 0; transition: opacity .5s; pointer-events: none; }
.halo.working .aura { opacity: 1; background: radial-gradient(circle, color-mix(in srgb, var(--c) 45%, transparent), transparent 70%); animation: hv-breathe 2s ease-in-out infinite; }
.halo.needs_you .aura { opacity: 1; background: #e5c07b; filter: blur(2px); animation: hv-pulse-ring 1.5s ease-out infinite; }
</style>
