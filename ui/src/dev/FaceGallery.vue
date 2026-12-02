<script setup lang="ts">
// Dev-only: every body at a few face scales, eyes still, with a centre guide.
import { useRoute } from 'vue-router'
import BotCharacter from '@/components/BotCharacter.vue'
import { BODIES } from '@/lib/character'
const route = useRoute()
const scales = String(route.query.s ?? '1,1.08,1.15').split(',').map(Number)
const eyes = String(route.query.e ?? 'dots') as any
const accs = String(route.query.a ?? 'none').split(',') as any[]
const only = route.query.b ? String(route.query.b).split(',') : null
</script>
<template>
  <div class="h-full overflow-auto p-4 bg-bg">
    <div v-for="sc in scales" :key="sc" class="flex items-center gap-2 mb-2">
      <div class="w-12 text-[12px] text-muted">{{ sc }}</div>
      <template v-for="b in (only ?? BODIES)" :key="b"><div v-for="acc in accs" :key="b + acc" class="relative rounded-lg bg-panel" style="width: 112px; height: 112px">
        <BotCharacter :look="{ body: b as any, eyes, accessory: acc }" color="#61AFEF" :size="112" mood="idle" still :face-scale="sc" />
        <div class="absolute inset-y-0 left-1/2 w-px bg-red-500/40 pointer-events-none" />
        <div class="absolute bottom-0 inset-x-0 text-center text-[9px] text-muted">{{ b }}{{ accs.length > 1 ? ' · ' + acc : '' }}</div>
      </div></template>
    </div>
  </div>
</template>
