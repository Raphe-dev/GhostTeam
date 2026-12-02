<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { convertFileSrc } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { api, type Entry } from '@/lib/api'
import { useHive } from '@/stores/hive'
import TreeNode from '@/components/TreeNode.vue'
import MarkdownView from '@/components/MarkdownView.vue'
import { stripFrontmatter } from '@/lib/markdown'
import { ago } from '@/lib/format'

const hive = useHive()
const route = useRoute()
const router = useRouter()
const tree = ref<Entry[]>([])
const sel = ref<string | null>(null)
const content = ref('')
const abs = ref('')
const editing = ref(false)
const draft = ref('')
const filter = ref('')
const dropping = ref(false)
const msg = ref('')

async function loadTree() { tree.value = await api.vaultTree().catch(() => []) }
const flat = computed(() => {
  const out: Entry[] = []
  const walk = (es: Entry[]) => es.forEach(e => (e.dir ? walk(e.children) : out.push(e)))
  walk(tree.value)
  return out
})
const filtered = computed(() => filter.value.trim() ? flat.value.filter(e => e.path.toLowerCase().includes(filter.value.toLowerCase())).slice(0, 200) : [])
const kind = computed(() => {
  const p = sel.value ?? ''
  if (/\.md$/i.test(p)) return 'md'
  if (/\.pdf$/i.test(p)) return 'pdf'
  if (/\.(png|jpe?g|gif|webp|svg)$/i.test(p)) return 'img'
  if (/\.(csv|tsv)$/i.test(p)) return 'csv'
  if (/\.(txt|json|ya?ml|toml|ts|js|rs|py|go|sh|css|html|vue|log|jsonl|xml|sql)$/i.test(p)) return 'text'
  return 'other'
})
const fm = computed(() => stripFrontmatter(content.value))
const csv = computed(() => {
  if (kind.value !== 'csv') return []
  const sep = sel.value?.endsWith('.tsv') ? '\t' : ','
  return content.value.split('\n').filter(Boolean).slice(0, 500).map(l => l.split(sep))
})
const entry = computed(() => flat.value.find(e => e.path === sel.value))

async function open(path: string) {
  sel.value = path; editing.value = false
  abs.value = await api.vaultAbs(path)
  content.value = ['md', 'csv', 'text'].includes(kind.value) ? await api.readFile(path).catch(e => String(e)) : ''
}
async function save() {
  if (!sel.value) return
  await api.writeFile(sel.value, draft.value)
  content.value = draft.value; editing.value = false
}
function wikilink(t: string) {
  const name = t.split('#')[0].toLowerCase()
  const hit = flat.value.find(e => e.name.toLowerCase() === `${name}.md` || e.path.toLowerCase() === `${name}.md` || e.name.toLowerCase() === name)
  if (hit) open(hit.path)
  else { const b = hive.bots.find(x => x.profile.name.toLowerCase() === name); if (b) router.push(`/bot/${encodeURIComponent(b.id)}`) }
}
function obsidian() {
  const vaultName = (hive.vault ?? '').split('/').pop() ?? ''
  openUrl(`obsidian://open?vault=${encodeURIComponent(vaultName)}${sel.value ? `&file=${encodeURIComponent(sel.value)}` : ''}`)
}
async function attach() {
  if (!abs.value) return
  await navigator.clipboard.writeText(`@${abs.value}`)
  msg.value = 'Path copied — paste it into any bot’s composer'
  setTimeout(() => (msg.value = ''), 2200)
}

let unlisten: (() => void) | null = null
onMounted(async () => {
  await loadTree()
  const f = route.query.file as string | undefined
  if (f) open(f)
  if (route.query.find) filter.value = String(route.query.find)
  unlisten = await getCurrentWebview().onDragDropEvent(async e => {
    if (e.payload.type === 'over' || e.payload.type === 'enter') dropping.value = true
    else if (e.payload.type === 'leave') dropping.value = false
    else if (e.payload.type === 'drop') {
      dropping.value = false
      const added = await api.importFiles(e.payload.paths)
      msg.value = `Added ${added.length} file${added.length === 1 ? '' : 's'} to Files/`
      setTimeout(() => (msg.value = ''), 2500)
      loadTree()
    }
  })
})
onUnmounted(() => unlisten?.())
watch(() => hive.vaultTick, () => { loadTree(); if (sel.value && !editing.value && ['md', 'csv', 'text'].includes(kind.value)) api.readFile(sel.value).then(c => (content.value = c)).catch(() => {}) })
watch(() => route.query.file, f => f && open(String(f)))
</script>

<template>
  <div class="h-full flex relative">
    <aside class="w-[280px] shrink-0 border-r border-line flex flex-col bg-bg-2/60">
      <div class="drag h-[52px] shrink-0 flex items-center px-4"><span class="font-semibold text-[14px]">Vault</span></div>
      <div class="px-3 pb-2"><input v-model="filter" class="input !py-1.5" placeholder="Filter files…" /></div>
      <div class="flex-1 overflow-y-auto px-2 pb-3">
        <template v-if="filter.trim()">
          <button v-for="e in filtered" :key="e.path" class="w-full text-left px-2 py-1 rounded-md text-[12px] hover:bg-panel-2 truncate" :class="sel === e.path ? 'bg-panel-2' : ''" @click="open(e.path)">{{ e.path }}</button>
        </template>
        <TreeNode v-for="e in tree" v-else :key="e.path" :e="e" :sel="sel" @pick="x => open(x.path)" />
      </div>
      <div class="p-3 border-t border-line text-[11px] text-muted">Drop files anywhere to add them to <span class="font-mono">Files/</span>.</div>
    </aside>

    <section class="flex-1 min-w-0 flex flex-col">
      <header class="drag h-[52px] shrink-0 flex items-center gap-2 px-5 border-b border-line">
        <div class="min-w-0 flex-1">
          <div class="font-medium text-[13px] truncate">{{ sel ?? 'Select a file' }}</div>
          <div v-if="entry" class="text-[11px] text-muted">Modified {{ ago(entry.modified) }}</div>
        </div>
        <div class="no-drag flex items-center gap-1.5">
          <span v-if="msg" class="text-ok text-[11.5px] hv-enter">{{ msg }}</span>
          <template v-if="sel">
            <button class="btn btn-ghost !py-1" @click="attach">📎 Copy as @path</button>
            <template v-if="kind === 'md' || kind === 'text' || kind === 'csv'">
              <button v-if="!editing" class="btn !py-1" @click="draft = content; editing = true">Edit</button>
              <template v-else><button class="btn btn-ghost !py-1" @click="editing = false">Cancel</button><button class="btn btn-primary !py-1" @click="save">Save</button></template>
            </template>
            <button class="btn btn-ghost !py-1" @click="revealItemInDir(abs)">Reveal</button>
          </template>
          <button class="btn !py-1" @click="obsidian">Open in Obsidian ↗</button>
        </div>
      </header>
      <div class="flex-1 min-h-0 overflow-auto">
        <div v-if="!sel" class="h-full grid place-items-center text-muted text-[13px]">
          <div class="text-center"><div class="text-4xl mb-2">🗂️</div>Your vault is plain files — bots read and write here.</div>
        </div>
        <textarea v-else-if="editing" v-model="draft" class="w-full h-full p-6 bg-bg font-mono text-[12.5px] leading-relaxed outline-none resize-none selectable" />
        <div v-else-if="kind === 'md'" class="max-w-[760px] mx-auto px-8 py-6">
          <pre v-if="fm.meta" class="mb-4 text-[11.5px] font-mono text-muted bg-panel-2 border border-line rounded-lg p-3 whitespace-pre-wrap selectable">{{ fm.meta }}</pre>
          <MarkdownView :source="fm.body" @wikilink="wikilink" />
        </div>
        <iframe v-else-if="kind === 'pdf'" :src="convertFileSrc(abs)" class="w-full h-full bg-white" />
        <div v-else-if="kind === 'img'" class="h-full grid place-items-center p-6"><img :src="convertFileSrc(abs)" class="max-w-full max-h-full rounded-lg shadow-lg" /></div>
        <div v-else-if="kind === 'csv'" class="p-4">
          <table class="text-[12px] border-collapse selectable">
            <tr v-for="(r, i) in csv" :key="i" :class="i === 0 ? 'font-semibold bg-panel-2' : ''"><td v-for="(c, j) in r" :key="j" class="border border-line px-2 py-1 whitespace-nowrap">{{ c }}</td></tr>
          </table>
        </div>
        <pre v-else-if="kind === 'text'" class="p-6 font-mono text-[12px] whitespace-pre-wrap selectable">{{ content }}</pre>
        <div v-else class="h-full grid place-items-center"><button class="btn" @click="api.openPath(abs)">Open with default app</button></div>
      </div>
    </section>

    <Transition name="fade">
      <div v-if="dropping" class="absolute inset-3 z-40 rounded-2xl border-2 border-dashed border-accent bg-accent/10 grid place-items-center pointer-events-none">
        <div class="text-center"><div class="text-4xl">📥</div><div class="mt-2 font-medium">Drop to add to Files/</div></div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.fade-enter-active, .fade-leave-active { transition: opacity .15s; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
