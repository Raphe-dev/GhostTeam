<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { api, type Check } from '@/lib/api'
import { useHive } from '@/stores/hive'

const hive = useHive()
const checks = ref<Check[]>([])
const ntfy = ref(hive.ntfyTopic ?? '')
const saved = ref(false)
onMounted(async () => { checks.value = await api.envCheck() })
async function switchVault() {
  const d = await open({ directory: true, multiple: false })
  if (typeof d === 'string') await hive.openVault(d, [])
}
async function saveNtfy() {
  await api.setNtfy(ntfy.value.trim() || null)
  hive.ntfyTopic = ntfy.value.trim() || null
  saved.value = true; setTimeout(() => (saved.value = false), 1500)
}
</script>

<template>
  <div class="h-full overflow-y-auto relative">
    <div class="drag absolute inset-x-0 top-0 h-[52px] z-10" />
    <div class="max-w-[760px] mx-auto px-8 pt-[60px] pb-12 space-y-6">
      <div class="text-[22px] font-semibold tracking-tight">Settings</div>

      <div class="card p-5">
        <div class="font-medium text-[13.5px]">Vault</div>
        <div class="mt-2 flex items-center gap-2">
          <div class="input font-mono !text-[12px] truncate">{{ hive.vault }}</div>
          <button class="btn" @click="revealItemInDir(hive.vault!)">Reveal</button>
          <button class="btn" @click="switchVault">Switch…</button>
        </div>
      </div>

      <div class="card p-5">
        <div class="font-medium text-[13.5px]">Appearance</div>
        <div class="mt-3 flex gap-2">
          <button class="btn" :class="hive.theme === 'dark' ? '!border-accent' : ''" @click="hive.theme !== 'dark' && hive.toggleTheme()">🌙 Dark</button>
          <button class="btn" :class="hive.theme === 'light' ? '!border-accent' : ''" @click="hive.theme !== 'light' && hive.toggleTheme()">☀️ Light</button>
        </div>
      </div>

      <div class="card p-5">
        <div class="font-medium text-[13.5px]">Notifications</div>
        <div class="text-[12px] text-muted mt-1">Desktop notifications fire when a bot needs you, finishes while GhostTeam is in the background, or writes a report. Optionally push to your phone with <a class="text-info underline cursor-pointer" @click="openUrl('https://ntfy.sh')">ntfy</a> (off by default).</div>
        <div class="mt-3 flex gap-2">
          <input v-model="ntfy" class="input" placeholder="ntfy topic or full URL (optional)" />
          <button class="btn" @click="saveNtfy">{{ saved ? 'Saved ✓' : 'Save' }}</button>
          <button class="btn" @click="api.testNotification()">Test</button>
        </div>
      </div>

      <div class="card p-5">
        <div class="font-medium text-[13.5px]">Environment</div>
        <div class="mt-3 space-y-1.5">
          <div v-for="c in checks" :key="c.id" class="flex items-center gap-3 text-[12.5px]">
            <span :class="c.ok ? 'text-ok' : c.optional ? 'text-muted' : 'text-bad'">{{ c.ok ? '✓' : c.optional ? '–' : '✕' }}</span>
            <span class="w-44">{{ c.label }}</span><span class="text-muted truncate">{{ c.detail }}</span>
          </div>
        </div>
      </div>

      <div class="card p-5 text-[12px] text-fg-2 leading-relaxed">
        <div class="font-medium text-[13.5px] text-fg mb-2">How GhostTeam uses Claude Code</div>
        <ul class="list-disc pl-5 space-y-1">
          <li>Every bot is a real interactive <span class="font-mono">claude</span> session in a terminal — never <span class="font-mono">-p</span>, stream-json or the Agent SDK.</li>
          <li>Text reaches a session only when you send it, or approve an Orchestrator request.</li>
          <li>Hooks and MCP are injected per session with <span class="font-mono">--settings</span> / <span class="font-mono">--mcp-config</span>; your <span class="font-mono">~/.claude</span> config is never modified and credentials are never read.</li>
          <li>The Claude Code Manager only reads <span class="font-mono">~/.claude/projects</span>; archiving copies files.</li>
          <li>No telemetry. GhostTeam is not affiliated with Anthropic.</li>
        </ul>
      </div>
    </div>
  </div>
</template>
