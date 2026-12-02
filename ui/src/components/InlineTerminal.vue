<script setup lang="ts">
// The bot is waiting on something GhostTeam can't turn into buttons (e.g. the first-run folder trust
// prompt): show the live Claude Code terminal right in the chat so you can answer without switching tabs.
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { attachTerminal, fitTerminal, focusTerminal, returnTerminal } from '@/stores/terminals'
import BotAvatar from './BotAvatar.vue'

const props = defineProps<{ id: string; name?: string; reason?: string | null }>()
const emit = defineEmits<{ (e: 'expand'): void }>()
const host = ref<HTMLElement>()
let ro: ResizeObserver | null = null

onMounted(() => {
  if (!host.value) return
  attachTerminal(props.id, host.value, false)
  ro = new ResizeObserver(() => fitTerminal(props.id))
  ro.observe(host.value)
  requestAnimationFrame(() => focusTerminal(props.id))
})
onBeforeUnmount(() => { ro?.disconnect(); returnTerminal(props.id) })
</script>

<template>
  <div class="hv-glow is-soft is-on is-amber rounded-2xl">
    <div class="relative z-[2] card !rounded-2xl overflow-hidden">
      <div class="flex items-center gap-3 px-4 pt-3 pb-2">
        <BotAvatar :bot="id" :size="36" mood="alert" :halo="false" class="-ml-1" />
        <div class="flex-1 min-w-0">
          <div class="text-[13px]"><span class="font-semibold">{{ name ?? id }}</span> <span class="text-fg-2">is waiting for you in Claude Code</span></div>
          <div class="text-[11.5px] text-muted truncate">{{ reason || 'Claude Code is asking something GhostTeam can’t show as buttons. Answer here with the arrow keys and Enter.' }}</div>
        </div>
        <button class="btn btn-ghost !py-1 text-[12px]" @click="emit('expand')">Open console ↗</button>
      </div>
      <div class="term mx-3 mb-3 rounded-xl overflow-hidden border border-line" @click="focusTerminal(id)">
        <div ref="host" class="absolute inset-0" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.term { position: relative; height: 230px; background: var(--hv-bg); }
</style>
