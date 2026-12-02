<script setup lang="ts">
import BotSchedules from '@/components/BotSchedules.vue'
import { ref } from 'vue'
const copied = ref(false)
async function use(text: string) {
  await navigator.clipboard.writeText(text)
  copied.value = true
  setTimeout(() => (copied.value = false), 2000)
}
</script>

<template>
  <div class="h-full overflow-y-auto relative">
    <div class="drag absolute inset-x-0 top-0 h-[52px] z-10" />
    <div class="max-w-[900px] mx-auto px-8 pt-[60px] pb-12">
      <div class="text-[22px] font-semibold tracking-tight">Schedules</div>
      <div class="text-muted text-[12.5px] mt-0.5">Recurring work for your bots. It runs inside Claude Code — GhostTeam never types into a session on its own.</div>
      <div class="mt-5 grid grid-cols-3 gap-3">
        <div class="card p-4"><div class="text-xl">🔁</div><div class="font-medium mt-1 text-[13px]">/loop</div><div class="text-[11.5px] text-muted mt-1">Runs inside a live bot session. Lost when the session closes; expires after ~7 days.</div></div>
        <div class="card p-4"><div class="text-xl">🖥️</div><div class="font-medium mt-1 text-[13px]">Desktop scheduled task</div><div class="text-[11.5px] text-muted mt-1">Claude Desktop runs it on this machine (app open, machine awake). GhostTeam discovers it automatically.</div></div>
        <div class="card p-4"><div class="text-xl">☁️</div><div class="font-medium mt-1 text-[13px]">/schedule (cloud)</div><div class="text-[11.5px] text-muted mt-1">Runs in Anthropic's cloud with your laptop closed. Minimum interval 1 hour.</div></div>
      </div>
      <div v-if="copied" class="mt-4 text-ok text-[12px]">Copied — paste it into the bot's composer.</div>
      <div class="mt-5 card"><BotSchedules @use="use" /></div>
    </div>
  </div>
</template>
