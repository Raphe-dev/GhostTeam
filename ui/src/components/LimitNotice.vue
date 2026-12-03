<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { useHive } from '@/stores/hive'

const props = defineProps<{ bot: string }>()
const hive = useHive()
const hit = computed(() => hive.statusOf(props.bot) === 'limited' ? hive.limits[props.bot] : undefined)

const now = ref(Date.now())
const t = setInterval(() => (now.value = Date.now()), 30e3)
onUnmounted(() => clearInterval(t))

const resetIn = computed(() => {
  const at = hit.value?.reset_at
  if (!at) return ''
  const m = Math.max(0, Math.round((at - now.value) / 60e3))
  const clock = new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
  return m < 1 ? `resets now (${clock})` : m < 60 ? `resets in ${m} min (${clock})` : `resets in ${Math.floor(m / 60)} h ${m % 60} min (${clock})`
})
</script>

<template>
  <div v-if="hit" class="mb-2 rounded-xl border border-warn/40 bg-warn/10 px-3 py-2 text-[12.5px]">
    <div class="flex items-center gap-2">
      <span>⏸</span>
      <span class="flex-1"><b>Usage limit reached</b>: {{ hit.text }}<span v-if="resetIn" class="text-fg-dim"> · {{ resetIn }}</span></span>
    </div>
    <label class="mt-1.5 flex items-center gap-2 text-fg-dim cursor-pointer select-none">
      <input type="checkbox" :checked="hive.autoContinue" @change="hive.setAutoContinue(($event.target as HTMLInputElement).checked)" />
      <span v-if="hit.reset_at">Continue automatically when the limit resets</span>
      <span v-else>Continue automatically when the limit resets (checking every 10 minutes)</span>
    </label>
  </div>
</template>
