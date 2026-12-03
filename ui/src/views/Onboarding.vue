<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { open } from '@tauri-apps/plugin-dialog'
import { homeDir, join } from '@tauri-apps/api/path'
import { openUrl } from '@tauri-apps/plugin-opener'
import { api, type Check, type ClaudeInstall, type ClaudeProfile } from '@/lib/api'
import { useHive } from '@/stores/hive'
import GhostLogo from '@/components/GhostLogo.vue'
import ThinkingOrb from '@/components/ThinkingOrb.vue'
import BotAvatar from '@/components/BotAvatar.vue'

const hive = useHive()
const router = useRouter()
const step = ref(0)
const installs = ref<ClaudeInstall[] | null>(null)
const chosen = ref('')
// Claude Code profiles (config folders like ~/.claude-work behind a `claude-work` alias)
const profiles = ref<ClaudeProfile[]>([])
const profile = ref('')
const checks = ref<Check[] | null>(null)
const path = ref('')
const busy = ref(false)
const err = ref('')
// the one bot you start with: a purple ghost, oval eyes, no accessory
const ORCHESTRATOR = { color: '#C678DD', look: { body: 'ghost', eyes: 'oval', accessory: 'none' } as const }
const INSTALL_URL = 'https://code.claude.com/docs/en/setup'
const optional = computed(() => (checks.value ?? []).filter(c => c.id !== 'claude'))

async function scan() {
  installs.value = null
  const [found, profs] = await Promise.all([api.claudeInstalls().catch(() => []), api.claudeProfiles().catch(() => [])])
  profiles.value = profs
  profile.value = (profs.find(p => p.active) ?? profs[0])?.dir ?? ''
  installs.value = found
  const current = installs.value.find(i => i.path === hive.claudeBin)
  chosen.value = (current ?? installs.value.find(i => i.version) ?? installs.value[0])?.path ?? ''
}
onMounted(async () => {
  path.value = await join(await homeDir(), 'Documents', 'GhostTeam')
  scan()
  api.envCheck().then(c => (checks.value = c)).catch(() => {})
})
async function next() {
  err.value = ''
  try {
    await api.setClaudeBin(chosen.value)
    if (profile.value) await api.setClaudeProfile(profile.value)
    hive.claudeBin = chosen.value
    step.value = 1
  } catch (e) { err.value = String(e) }
}
async function choose() {
  const d = await open({ directory: true, multiple: false, title: 'Choose a folder or an existing Obsidian vault' })
  if (typeof d === 'string') path.value = d
}
async function finish() {
  busy.value = true; err.value = ''
  try {
    await hive.openVault(path.value, ['Orchestrator'])
    // a fresh start lands on the chat alone: forget side-panel and per-bot UI state from an earlier setup
    for (const k of ['hive.panelOpen', 'hive.panelW', 'hive.unread', 'hive.teamsCollapsed', 'hive.roomTeam']) localStorage.removeItem(k)
    router.push('/bot/Orchestrator')
  } catch (e) { err.value = String(e); busy.value = false }
}
</script>

<template>
  <div class="h-full relative overflow-hidden grid place-items-center">
    <div class="drag absolute inset-x-0 top-0 h-10" />
    <!-- aurora -->
    <div class="absolute -top-40 -left-40 w-[600px] h-[600px] rounded-full bg-[#c678dd] opacity-[.18] blur-[120px]" style="animation: hv-aurora 14s ease-in-out infinite" />
    <div class="absolute -bottom-40 -right-20 w-[560px] h-[560px] rounded-full bg-[#61afef] opacity-[.14] blur-[120px]" style="animation: hv-aurora 18s ease-in-out infinite reverse" />
    <div class="absolute top-1/3 right-1/4 w-[380px] h-[380px] rounded-full bg-[#98c379] opacity-[.10] blur-[120px]" style="animation: hv-aurora 16s ease-in-out infinite" />

    <div class="relative w-[600px] max-w-[92vw]">
      <Transition name="step" mode="out-in">
        <!-- 0: find Claude Code -->
        <div v-if="step === 0" key="0" class="card glass p-8">
          <div class="flex items-center gap-3">
            <GhostLogo :size="40" active />
            <div>
              <div class="text-[22px] font-semibold tracking-tight">Welcome to GhostTeam</div>
              <div class="text-muted text-[13px]">A local team of bots that live in real Claude Code sessions.</div>
            </div>
          </div>

          <div class="mt-6 label">Claude Code</div>
          <div v-if="!installs" class="py-8 grid place-items-center"><ThinkingOrb :size="32" /><div class="hv-shimmer mt-3 text-[12.5px]">Looking for Claude Code…</div></div>

          <!-- none found -->
          <div v-else-if="!installs.length" class="mt-2 px-4 py-4 rounded-xl bg-bad/10 border border-bad/30 hv-enter">
            <div class="flex items-center gap-3">
              <span class="w-6 h-6 grid place-items-center rounded-full text-[12px] font-bold bg-bad/20 text-bad">!</span>
              <div class="flex-1">
                <div class="text-[13.5px] font-medium">GhostTeam requires Claude Code</div>
                <div class="text-[12px] text-muted">We couldn't find a <span class="font-mono">claude</span> install on this Mac. Install it, sign in once in a terminal, then check again.</div>
              </div>
            </div>
            <div class="mt-3 flex gap-2 justify-end">
              <button class="btn" @click="openUrl(INSTALL_URL)">Install Claude Code ↗</button>
              <button class="btn btn-primary" @click="scan">Check again</button>
            </div>
          </div>

          <!-- one found -->
          <div v-else-if="installs.length === 1" class="mt-2 flex items-center gap-3 px-3 py-2.5 rounded-xl bg-panel-2/70 border border-line hv-enter">
            <span class="w-5 h-5 grid place-items-center rounded-full text-[11px] font-bold bg-ok/20 text-ok">✓</span>
            <div class="min-w-0 flex-1">
              <div class="text-[13px] font-medium">Found Claude Code <span v-if="installs[0].version" class="text-muted font-normal">{{ installs[0].version }}</span></div>
              <div class="text-[11.5px] text-muted font-mono truncate">{{ installs[0].path }}</div>
            </div>
          </div>

          <!-- several: pick one -->
          <div v-else class="mt-2 hv-enter">
            <div class="text-[12px] text-muted mb-2">Found {{ installs.length }} Claude Code installs. Which one should your bots use?</div>
            <div class="space-y-1.5">
              <button v-for="i in installs" :key="i.path" class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl border text-left transition"
                      :class="chosen === i.path ? 'border-accent/60 bg-accent/5' : 'border-line bg-panel-2/50 hover:border-line-2'" @click="chosen = i.path">
                <span class="w-4 h-4 rounded-full border grid place-items-center" :class="chosen === i.path ? 'border-accent' : 'border-line-2'">
                  <span v-if="chosen === i.path" class="w-2 h-2 rounded-full bg-accent" />
                </span>
                <div class="min-w-0 flex-1">
                  <div class="text-[13px] font-medium">{{ i.version ?? 'Unknown version' }}</div>
                  <div class="text-[11.5px] text-muted font-mono truncate">{{ i.path }}</div>
                </div>
              </button>
            </div>
          </div>

          <!-- several profiles (e.g. a `claude-work` alias): pick the account bots use -->
          <div v-if="installs?.length && profiles.length > 1" class="mt-5 hv-enter">
            <div class="label">Profile</div>
            <div class="text-[12px] text-muted mt-1 mb-2">You have {{ profiles.length }} Claude Code profiles, each with its own login and history. Which one should your bots use?</div>
            <div class="space-y-1.5">
              <button v-for="p in profiles" :key="p.dir" class="w-full flex items-center gap-3 px-3 py-2.5 rounded-xl border text-left transition"
                      :class="profile === p.dir ? 'border-accent/60 bg-accent/5' : 'border-line bg-panel-2/50 hover:border-line-2'" @click="profile = p.dir">
                <span class="w-4 h-4 rounded-full border grid place-items-center" :class="profile === p.dir ? 'border-accent' : 'border-line-2'">
                  <span v-if="profile === p.dir" class="w-2 h-2 rounded-full bg-accent" />
                </span>
                <div class="min-w-0 flex-1">
                  <div class="text-[13px] font-medium font-mono">{{ p.name }} <span v-if="p.default" class="text-muted font-sans font-normal text-[11.5px]">default</span></div>
                  <div class="text-[11.5px] text-muted font-mono truncate">{{ p.dir }}</div>
                </div>
              </button>
            </div>
          </div>

          <!-- the rest, compact -->
          <div v-if="installs?.length && optional.length" class="mt-4 flex flex-wrap gap-1.5">
            <span v-for="c in optional" :key="c.id" class="chip !text-[11px]" :class="c.ok ? '' : 'opacity-60'" :title="c.detail">
              <span :class="c.ok ? 'text-ok' : 'text-muted'">{{ c.ok ? '✓' : '–' }}</span> {{ c.label }}
            </span>
          </div>

          <div class="mt-5 text-[11.5px] text-muted leading-relaxed">
            GhostTeam uses your existing <span class="font-mono">claude</span> install and login — no API keys. It runs real interactive sessions, never <span class="font-mono">claude -p</span>, never reads your credentials, and never edits <span class="font-mono">~/.claude/settings.json</span>.
          </div>
          <div v-if="err" class="mt-3 text-bad text-[12px]">{{ err }}</div>
          <div class="mt-6 flex justify-end">
            <button class="btn btn-primary" :disabled="!chosen" @click="next">Continue →</button>
          </div>
        </div>

        <!-- 1: vault + your orchestrator -->
        <div v-else key="1" class="card glass p-8">
          <div class="flex items-center gap-4">
            <BotAvatar :look="ORCHESTRATOR.look" :color="ORCHESTRATOR.color" :size="72" :halo="false" mood="happy" />
            <div>
              <div class="text-[18px] font-semibold">Meet your Orchestrator</div>
              <div class="text-muted text-[12.5px] mt-0.5">Your team lead. It's the only bot you start with; it can help you create the rest.</div>
            </div>
          </div>
          <div class="mt-6 label">Your vault</div>
          <div class="text-muted text-[12.5px] mt-1">Everything — bot memory, reports, schedules, files — is plain Markdown in one folder. Open it in Obsidian any time.</div>
          <div class="mt-3 flex gap-2">
            <input v-model="path" class="input font-mono !text-[12px]" />
            <button class="btn" @click="choose">Choose…</button>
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
