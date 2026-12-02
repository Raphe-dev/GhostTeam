<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { useHive } from '@/stores/hive'
import Sidebar from '@/components/Sidebar.vue'
import CommandPalette from '@/components/CommandPalette.vue'
import Onboarding from '@/views/Onboarding.vue'
import ThinkingOrb from '@/components/ThinkingOrb.vue'

const hive = useHive()
function onKey(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); hive.paletteOpen = !hive.paletteOpen }
}
onMounted(() => { hive.init(); window.addEventListener('keydown', onKey) })
onUnmounted(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <div v-if="!hive.ready" class="h-full grid place-items-center"><ThinkingOrb :size="48" /></div>
  <Onboarding v-else-if="!hive.vault" />
  <div v-else class="h-full flex">
    <Sidebar />
    <main class="flex-1 min-w-0 h-full relative">
      <RouterView v-slot="{ Component, route }">
        <component :is="Component" :key="route.name === 'bot' ? 'bot' : route.path" />
      </RouterView>
    </main>
    <CommandPalette />
  </div>
</template>
