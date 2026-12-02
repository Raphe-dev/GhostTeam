<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useHive } from '@/stores/hive'

const hive = useHive()
const router = useRouter()
const q = ref('')
const sel = ref(0)
const input = ref<HTMLInputElement>()

const items = computed(() => {
  const base = [
    { icon: '🏠', label: 'Mission Control', run: () => router.push('/') },
    { icon: '👥', label: 'Team Room', run: () => router.push('/team') },
    { icon: '🗂️', label: 'Vault', run: () => router.push('/vault') },
    { icon: '⏰', label: 'Schedules', run: () => router.push('/schedules') },
    { icon: '📊', label: 'Claude Code Manager', run: () => router.push('/manager') },
    { icon: '⚙️', label: 'Settings', run: () => router.push('/settings') },
    { icon: '🌓', label: 'Toggle theme', run: () => hive.toggleTheme() },
    ...hive.bots.map(b => ({ icon: b.profile.avatar, label: `${b.profile.name} — ${b.profile.role}`, run: () => router.push(`/bot/${encodeURIComponent(b.id)}`) })),
    ...hive.bots.filter(b => !hive.sessions[b.id]?.alive).map(b => ({ icon: '▶', label: `Start ${b.profile.name}`, run: () => { hive.start(b.id); router.push(`/bot/${encodeURIComponent(b.id)}`) } })),
  ]
  const t = q.value.toLowerCase().trim()
  if (!t) return base
  const out = base.filter(i => i.label.toLowerCase().includes(t))
  out.push({ icon: '🔎', label: `Search Claude Code history for “${q.value}”`, run: () => router.push({ path: '/manager', query: { q: q.value } }) })
  return out
})
watch(q, () => (sel.value = 0))
watch(() => hive.paletteOpen, o => { if (o) { q.value = ''; nextTick(() => input.value?.focus()) } })

function run(i: number) {
  const it = items.value[i]
  if (!it) return
  hive.paletteOpen = false
  it.run()
}
function onKey(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') { sel.value = Math.min(items.value.length - 1, sel.value + 1); e.preventDefault() }
  if (e.key === 'ArrowUp') { sel.value = Math.max(0, sel.value - 1); e.preventDefault() }
  if (e.key === 'Enter') run(sel.value)
  if (e.key === 'Escape') hive.paletteOpen = false
}
</script>

<template>
  <Transition name="pal">
    <div v-if="hive.paletteOpen" class="fixed inset-0 z-50 bg-black/40 backdrop-blur-[2px] flex justify-center pt-[14vh]" @mousedown.self="hive.paletteOpen = false">
      <div class="w-[560px] h-fit card glass overflow-hidden">
        <input ref="input" v-model="q" class="w-full bg-transparent px-5 py-4 text-[15px] outline-none border-b border-line" placeholder="Jump to a bot, view or action…" @keydown="onKey" />
        <div class="max-h-[50vh] overflow-y-auto p-1.5">
          <button v-for="(it, i) in items" :key="it.label" class="w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-[13px]"
                  :class="i === sel ? 'bg-panel-2' : ''" @mouseenter="sel = i" @click="run(i)">
            <span class="w-5 text-center">{{ it.icon }}</span><span class="truncate">{{ it.label }}</span>
            <span v-if="i === sel" class="ml-auto kbd">↵</span>
          </button>
        </div>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.pal-enter-active, .pal-leave-active { transition: opacity .15s; }
.pal-enter-from, .pal-leave-to { opacity: 0; }
</style>
