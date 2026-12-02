<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { homeDir, join } from '@tauri-apps/api/path'
import { openUrl } from '@tauri-apps/plugin-opener'
import { api, type Check } from '@/lib/api'
import { useHive } from '@/stores/hive'
import GhostLogo from '@/components/GhostLogo.vue'
import ThinkingOrb from '@/components/ThinkingOrb.vue'
import BotAvatar from '@/components/BotAvatar.vue'

const hive = useHive()
const step = ref(0)
const checks = ref<Check[] | null>(null)
const path = ref('')
const busy = ref(false)
const err = ref('')
const STARTERS = [
  { name: 'Orchestrator', avatar: '👻', color: '#C678DD', look: { body: 'ghost', eyes: 'dots', accessory: 'headset' } as const, role: 'Team lead — plans, briefs bots, summarises' },
  { name: 'Coder', avatar: '🛠️', color: '#61AFEF', look: { body: 'boxy', eyes: 'pixel', accessory: 'antenna' } as const, role: 'Implements features and fixes' },
  { name: 'Reviewer', avatar: '🔍', color: '#56B6C2', look: { body: 'capsule', eyes: 'oval', accessory: 'glasses' } as const, role: 'Reviews diffs for bugs and security' },
  { name: 'Researcher', avatar: '🔭', color: '#98C379', look: { body: 'cloud', eyes: 'dots', accessory: 'sprout' } as const, role: 'Web research with Chrome, writes briefs' },
  { name: 'Ops', avatar: '📡', color: '#E5C07B', look: { body: 'boxy', eyes: 'visor', accessory: 'twin' } as const, role: 'Daily briefs and scheduled checks' },
]
const picked = ref<string[]>(STARTERS.map(s => s.name))

onMounted(async () => {
  path.value = await join(await homeDir(), 'Documents', 'GhostTeam')
  checks.value = await api.envCheck()
})
async function choose() {
  const d = await open({ directory: true, multiple: false, title: 'Choose a folder or an existing Obsidian vault' })
  if (typeof d === 'string') path.value = d
}
async function finish() {
  busy.value = true; err.value = ''
  try { await hive.openVault(path.value, picked.value) } catch (e) { err.value = String(e); busy.value = false }
}
const cheer = ref<string | null>(null)
function toggle(n: string) {
  const on = !picked.value.includes(n)
  picked.value = on ? [...picked.value, n] : picked.value.filter(x => x !== n)
  if (on) { cheer.value = n; setTimeout(() => cheer.value === n && (cheer.value = null), 1800) }
}
</script>

<template>
  <div class="h-full relative overflow-hidden grid place-items-center">
    <div class="drag absolute inset-x-0 top-0 h-10" />
    <!-- aurora -->
    <div class="absolute -top-40 -left-40 w-[600px] h-[600px] rounded-full bg-[#c678dd] opacity-[.18] blur-[120px]" style="animation: hv-aurora 14s ease-in-out infinite" />
    <div class="absolute -bottom-40 -right-20 w-[560px] h-[560px] rounded-full bg-[#61afef] opacity-[.14] blur-[120px]" style="animation: hv-aurora 18s ease-in-out infinite reverse" />
    <div class="absolute top-1/3 right-1/4 w-[380px] h-[380px] rounded-full bg-[#98c379] opacity-[.10] blur-[120px]" style="animation: hv-aurora 16s ease-in-out infinite" />

    <div class="relative w-[640px] max-w-[92vw]">
      <Transition name="step" mode="out-in">
        <!-- 0: welcome + environment -->
        <div v-if="step === 0" key="0" class="card glass p-8">
          <div class="flex items-center gap-3">
            <GhostLogo :size="40" active />
            <div>
              <div class="text-[22px] font-semibold tracking-tight">Welcome to GhostTeam</div>
              <div class="text-muted text-[13px]">A local team of bots that live in real Claude Code sessions.</div>
            </div>
          </div>
          <div class="mt-6 label">Environment</div>
          <div v-if="!checks" class="py-8 grid place-items-center"><ThinkingOrb :size="32" /><div class="hv-shimmer mt-3 text-[12.5px]">Checking your setup…</div></div>
          <div v-else class="mt-2 space-y-1.5">
            <div v-for="(c, i) in checks" :key="c.id" class="flex items-center gap-3 px-3 py-2 rounded-xl bg-panel-2/70 border border-line hv-enter" :style="{ animationDelay: i * 70 + 'ms' }">
              <span class="w-5 h-5 grid place-items-center rounded-full text-[11px] font-bold"
                    :class="c.ok ? 'bg-ok/20 text-ok' : c.optional ? 'bg-panel text-muted' : 'bg-bad/20 text-bad'">{{ c.ok ? '✓' : c.optional ? '–' : '!' }}</span>
              <div class="min-w-0 flex-1">
                <div class="text-[13px] font-medium">{{ c.label }} <span v-if="c.optional" class="text-muted font-normal text-[11px]">optional</span></div>
                <div class="text-[11.5px] text-muted truncate">{{ c.detail }}</div>
              </div>
              <button v-if="!c.ok && c.help" class="btn btn-ghost !py-0.5 text-[11.5px]" @click="openUrl(c.help!)">Get it ↗</button>
            </div>
          </div>
          <div class="mt-5 text-[11.5px] text-muted leading-relaxed">
            GhostTeam uses your existing <span class="font-mono">claude</span> install and login — no API keys. It runs real interactive sessions, never <span class="font-mono">claude -p</span>, never reads your credentials, and never edits <span class="font-mono">~/.claude/settings.json</span>.
          </div>
          <div class="mt-6 flex justify-end">
            <button class="btn btn-primary" :disabled="!checks || !checks.find(c => c.id === 'claude')?.ok" @click="step = 1">Continue →</button>
          </div>
        </div>

        <!-- 1: vault + team -->
        <div v-else key="1" class="card glass p-8">
          <div class="text-[18px] font-semibold">Your vault</div>
          <div class="text-muted text-[12.5px] mt-1">Everything — bot memory, reports, schedules, files — is plain Markdown in one folder. Open it in Obsidian any time.</div>
          <div class="mt-4 flex gap-2">
            <input v-model="path" class="input font-mono !text-[12px]" />
            <button class="btn" @click="choose">Choose…</button>
          </div>
          <div class="mt-6 label">Starter team</div>
          <div class="mt-2 grid grid-cols-1 gap-1.5">
            <button v-for="s in STARTERS" :key="s.name" class="flex items-center gap-3 px-3 py-2 rounded-xl border text-left transition"
                    :class="picked.includes(s.name) ? 'border-accent/60 bg-accent/5' : 'border-line opacity-60'" @click="toggle(s.name)">
              <BotAvatar :look="s.look" :color="s.color" :size="46" :halo="false" :mood="picked.includes(s.name) ? (cheer === s.name ? 'happy' : 'idle') : 'sleep'" />
              <div class="flex-1"><div class="text-[13px] font-medium">{{ s.name }}</div><div class="text-[11.5px] text-muted">{{ s.role }}</div></div>
              <span class="w-5 h-5 rounded-md border grid place-items-center text-[11px]" :class="picked.includes(s.name) ? 'bg-accent border-accent text-white' : 'border-line-2'">{{ picked.includes(s.name) ? '✓' : '' }}</span>
            </button>
          </div>
          <div v-if="err" class="mt-3 text-bad text-[12px]">{{ err }}</div>
          <div class="mt-6 flex justify-between">
            <button class="btn btn-ghost" @click="step = 0">← Back</button>
            <button class="btn btn-primary" :disabled="busy || !path" @click="finish">
              <ThinkingOrb v-if="busy" :size="14" /> Create my GhostTeam
            </button>
          </div>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.step-enter-active, .step-leave-active { transition: opacity .3s, transform .3s; }
.step-enter-from { opacity: 0; transform: translateX(20px); }
.step-leave-to { opacity: 0; transform: translateX(-20px); }
</style>
