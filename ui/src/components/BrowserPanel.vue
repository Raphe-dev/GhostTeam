<script setup lang="ts">
import { computed, ref } from 'vue'
import { api } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { prettyToolName, toolLabel } from '@/lib/transcript'
import { ago } from '@/lib/format'

const props = defineProps<{ bot: string; chrome: boolean }>()
const hive = useHive()
const events = computed(() =>
  (hive.hookEvents[props.bot] ?? []).filter(e => e.event === 'PreToolUse' && /chrome|playwright|WebFetch|WebSearch/i.test(e.tool ?? '')).slice().reverse(),
)
// The bot's Chrome tabs: Claude in Chrome tools carry the tab id; the latest URL seen for each.
const tabs = computed(() => {
  const byKey = new Map<string, { tabId: number | null; url: string; ts: number }>()
  for (const e of hive.hookEvents[props.bot] ?? []) {
    const id = typeof e.input?.tabId === 'number' ? e.input.tabId : null
    const u = typeof e.input?.url === 'string' && /^https?:/.test(e.input.url) ? e.input.url : null
    if (id == null && !u) continue
    const key = id != null ? `t${id}` : `u${u}`
    const prev = byKey.get(key)
    byKey.set(key, { tabId: id, url: u ?? prev?.url ?? '', ts: e.ts })
  }
  return [...byKey.values()].filter(t => t.url || t.tabId != null).sort((a, b) => b.ts - a.ts).slice(0, 10)
})
const busy = ref<string | null>(null)
const err = ref('')
async function focus(t: { tabId: number | null; url: string }) {
  err.value = ''; busy.value = `${t.tabId}${t.url}`
  try { await api.focusChromeTab(t.tabId, t.url || null) } catch (e) { err.value = String(e) } finally { busy.value = null }
}
</script>

<template>
  <div class="h-full overflow-y-auto">
    <div v-if="!chrome" class="m-3 p-3 rounded-xl border border-line bg-panel-2 text-[12px] text-fg-2">
      🌐 Chrome is off for this bot. Turn it on in the bot's settings to launch with <span class="font-mono">--chrome</span> (uses the Claude in Chrome extension and your own sign-ins).
    </div>
    <div v-if="tabs.length" class="px-3 pt-3">
      <div class="label mb-1.5">Tabs <span class="normal-case font-normal text-muted">· click to show it in Chrome</span></div>
      <button v-for="t in tabs" :key="`${t.tabId}${t.url}`" class="w-full flex items-center gap-2 px-2 py-1.5 -mx-2 rounded-lg text-left hover:bg-panel-2 transition"
              :disabled="!!busy" @click="focus(t)">
        <span>{{ busy === `${t.tabId}${t.url}` ? '⏳' : '🗂' }}</span>
        <span class="truncate flex-1 text-[12px] text-info font-mono">{{ t.url || `Tab ${t.tabId}` }}</span>
        <span class="text-[10.5px] text-muted shrink-0">{{ ago(t.ts) }}</span>
      </button>
      <div v-if="err" class="mt-1.5 text-[11.5px] text-bad">{{ err }}</div>
    </div>
    <div class="px-3 pt-3 label">Browser activity</div>
    <div v-if="!events.length" class="p-3 text-muted text-[12px]">No browser actions yet in this app session.</div>
    <div v-for="(e, i) in events" :key="i" class="px-3 py-2 border-b border-line text-[12px] hv-enter">
      <div class="flex items-center gap-2"><span>🌐</span><span class="font-medium">{{ prettyToolName(e.tool ?? '') }}</span><span class="text-muted text-[10.5px] ml-auto">{{ ago(e.ts) }}</span></div>
      <div class="font-mono text-[11px] text-muted truncate mt-0.5">{{ toolLabel(e.tool ?? '', e.input) || JSON.stringify(e.input).slice(0, 120) }}</div>
    </div>
  </div>
</template>
