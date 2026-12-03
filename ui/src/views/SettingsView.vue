<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { api, type Check, type ClaudeProfile } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { initVoice, POCKET_VOICES, preparePocket, refreshSpeech, removePocket, setGender, setSpeech, speech, testSpeech, voice, voiceLabel, type Gender, type Lang } from '@/lib/voice'

const hive = useHive()
const checks = ref<Check[]>([])
const ntfy = ref(hive.ntfyTopic ?? '')
const saved = ref(false)
const profiles = ref<ClaudeProfile[]>([])
const profileSaved = ref(false)
onMounted(async () => {
  initVoice(); refreshSpeech()
  api.claudeProfiles().then(p => (profiles.value = p)).catch(() => {})
  checks.value = await api.envCheck()
})
async function setProfile(dir: string) {
  await api.setClaudeProfile(dir)
  profiles.value = await api.claudeProfiles()
  profileSaved.value = true; setTimeout(() => (profileSaved.value = false), 1500)
}
const LANGS: { id: Lang; label: string }[] = [{ id: 'en', label: 'English' }, { id: 'fr', label: 'French' }]
const SPEEDS = [1, 1.15, 1.3, 1.45, 1.6]
const mb = (b: number) => `${Math.round(b / 1e6)} MB`
function pickVoice(lang: Lang, v: string) {
  setSpeech(lang === 'fr' ? { voiceFr: v } : { voiceEn: v })
  testSpeech(lang)
}
async function chooseGender(g: Gender) {
  setGender(g)
  if (speech.installed && speech.models.includes(voice.lang)) testSpeech(voice.lang)
}
async function test(lang: Lang) {
  if (!speech.installed || !speech.models.includes(lang)) await preparePocket(lang)
  testSpeech(lang)
}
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

      <div v-if="profiles.length > 1" class="card p-5">
        <div class="font-medium text-[13.5px]">Claude Code profile <span v-if="profileSaved" class="text-ok text-[12px] font-normal ml-1">Saved ✓</span></div>
        <div class="text-[12px] text-muted mt-1">The login and history your bots use. Bots already running keep their profile until you restart them.</div>
        <div class="mt-3 flex flex-wrap gap-2">
          <button v-for="p in profiles" :key="p.dir" class="btn font-mono !text-[12px]" :class="p.active ? '!border-accent' : ''" :title="p.dir" @click="!p.active && setProfile(p.dir)">{{ p.name }}</button>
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
        <div class="font-medium text-[13.5px]">Voice</div>
        <div v-if="hive.platform !== 'linux'" class="mt-3 flex items-center gap-3 text-[12.5px]">
          <span class="w-16 text-fg-2">Mic</span>
          <span class="flex-1 text-muted text-[11.5px]">If the mic hears nothing, {{ hive.platform === 'windows' ? 'Windows' : 'macOS' }} may be blocking it. Allow GhostTeam there.</span>
          <button class="btn !py-0.5 text-[12px]" @click="api.openMicSettings()">Open microphone settings</button>
        </div>
        <div class="text-[13px] font-medium mt-5">Bot voices</div>
        <div class="text-[12px] text-muted mt-1">How bots sound when you turn on 🔊 in a chat. They speak with Kyutai's <span class="font-mono">Pocket TTS</span>, which runs on this Mac's CPU: nothing they say is sent anywhere. One-time download: 8 MB, plus about 215 MB per language.</div>
        <div v-if="!speech.available" class="mt-3 text-[12.5px] text-fg-2">Pocket TTS doesn't have a build for this computer yet, so bots can't speak here. The mic still works.</div>
        <template v-else>
        <div class="mt-4 flex items-center gap-3 text-[12.5px]">
          <span class="w-16 text-fg-2">Voice</span>
          <div class="flex gap-1">
            <button v-for="g in (['female', 'male'] as const)" :key="g" class="btn !py-0.5 !px-3 !text-[12px]" :class="speech.gender === g ? '!border-accent' : ''" @click="chooseGender(g)">{{ g === 'female' ? 'Female' : 'Male' }}</button>
          </div>
        </div>

        <div class="mt-3 flex items-center gap-3 text-[12.5px]">
          <span class="w-16 text-fg-2">Speed</span>
          <div class="flex gap-1">
            <button v-for="r in SPEEDS" :key="r" class="btn !py-0.5 !px-2.5 font-mono !text-[11.5px]" :class="Math.abs(speech.rate - r) < 0.01 ? '!border-accent' : ''" @click="setSpeech({ rate: r })">{{ r.toFixed(2).replace(/0$/, '') }}×</button>
          </div>
          <input type="range" min="0.9" max="1.9" step="0.05" :value="speech.rate" class="flex-1 accent-[var(--hv-accent)]" @input="setSpeech({ rate: Number(($event.target as HTMLInputElement).value) })" />
          <span class="font-mono text-[11.5px] w-10 text-right">{{ speech.rate.toFixed(2) }}×</span>
        </div>

        <div class="mt-3 space-y-2">
          <div v-for="l in LANGS" :key="l.id" class="flex items-center gap-3 text-[12.5px]">
            <span class="w-16 text-fg-2">{{ l.label }}</span>
            <select class="input !w-44 !py-1" :value="l.id === 'fr' ? speech.voiceFr : speech.voiceEn" @change="pickVoice(l.id, ($event.target as HTMLSelectElement).value)">
              <option v-for="v in POCKET_VOICES[speech.gender]" :key="v" :value="v">{{ voiceLabel(v) }}</option>
            </select>
            <template v-if="speech.preparing === l.id">
              <div class="flex-1 h-1.5 rounded-full bg-panel-2 overflow-hidden"><div class="h-full bg-accent transition-all" :style="{ width: (speech.total ? Math.max(3, 100 * speech.got / speech.total) : 3) + '%' }" /></div>
              <span class="text-muted text-[11.5px] w-28 text-right">{{ speech.got ? `${mb(speech.got)} of ~${mb(speech.total)}` : 'Starting…' }}</span>
            </template>
            <template v-else-if="speech.installing">
              <span class="text-muted text-[11.5px]">Downloading Pocket TTS…</span>
            </template>
            <template v-else>
              <button class="btn !py-0.5 text-[12px]" :disabled="!!speech.preparing || speech.installing" @click="test(l.id)">
                {{ !speech.models.includes(l.id) ? `Download · ~215 MB` : !speech.installed ? 'Download · 8 MB' : '▶ Test' }}
              </button>
              <span v-if="!speech.models.includes(l.id)" class="text-muted text-[11.5px]">Bots stay quiet in {{ l.label }} until it's downloaded</span>
            </template>
          </div>
        </div>

        <label class="mt-4 flex items-start gap-2.5 text-[12.5px] cursor-pointer">
          <input type="checkbox" class="mt-0.5 accent-[var(--hv-accent)]" :checked="speech.spokenStyle" @change="setSpeech({ spokenStyle: ($event.target as HTMLInputElement).checked })" />
          <span>
            <span class="font-medium">Write replies to be heard</span>
            <span class="block text-muted text-[11.5px]">While 🔊 is on, bots answer the way people talk: short sentences, no markdown, no paths or code read out. Anything you need to see goes at the end, below a line, and isn't spoken.</span>
          </span>
        </label>

        </template>
        <div v-if="speech.error" class="mt-2 text-bad text-[12px]">{{ speech.error }}</div>
        <div v-if="speech.installed" class="mt-3 flex items-center gap-2 text-[11.5px] text-muted">
          <span>Pocket TTS uses {{ mb(speech.diskBytes) }} on disk.</span>
          <button class="hover:text-bad underline" @click="removePocket">Remove it</button>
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
          <li>The Claude Code Manager only reads your profile's <span class="font-mono">projects</span> folder (<span class="font-mono">~/.claude/projects</span> by default); archiving copies files.</li>
          <li>No telemetry. GhostTeam is not affiliated with Anthropic.</li>
        </ul>
      </div>
    </div>
  </div>
</template>
