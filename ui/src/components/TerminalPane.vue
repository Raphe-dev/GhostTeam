<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { attachTerminal, fitTerminal, focusTerminal } from '@/stores/terminals'

const props = defineProps<{ id: string; alive: boolean; visible?: boolean }>()
defineEmits<{ (e: 'start'): void }>()
const host = ref<HTMLElement>()
let ro: ResizeObserver | null = null

function mount() {
  if (host.value) attachTerminal(props.id, host.value)
}
onMounted(() => {
  mount()
  ro = new ResizeObserver(() => fitTerminal(props.id))
  if (host.value) ro.observe(host.value)
})
onBeforeUnmount(() => ro?.disconnect())
watch(() => props.id, () => { if (host.value) host.value.innerHTML = ''; mount() })
watch(() => props.visible, v => { if (v) { mount(); requestAnimationFrame(() => { fitTerminal(props.id); focusTerminal(props.id) }) } })
</script>

<template>
  <div class="relative h-full bg-bg">
    <div ref="host" class="absolute inset-0" />
    <div v-if="!alive" class="absolute inset-x-0 bottom-0 p-3 flex items-center justify-between glass border-t border-line text-[12px]">
      <span class="text-muted">Session not running</span>
      <button class="btn btn-primary !py-1" @click="$emit('start')">▶ Start session</button>
    </div>
  </div>
</template>
