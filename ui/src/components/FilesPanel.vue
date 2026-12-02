<script setup lang="ts">
// Browse the bot's working folder and read what's in it: markdown rendered, images shown, text with
// line numbers. Read-only. Files the bot touched this session are listed first.
import { computed, reactive, ref, watch } from 'vue'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import { api, type FileView, type FsEntry } from '@/lib/api'
import { useHive } from '@/stores/hive'
import { renderMarkdown } from '@/lib/markdown'
import { baseName, isDocFile, isMarkdown } from '@/lib/files'
import { ago } from '@/lib/format'

const props = defineProps<{ bot: string; root: string; focus?: string | null }>()
const emit = defineEmits<{ (e: 'open-diff', file: string): void }>()
const hive = useHive()

const kids = reactive<Record<string, FsEntry[]>>({})
const open = reactive<Record<string, boolean>>({})
const err = ref('')
const file = ref<FileView | null>(null)
const loadingFile = ref(false)
const raw = ref(false)

async function loadDir(dir: string) {
  try { kids[dir] = await api.fsList(dir) } catch (e) { err.value = String(e) }
}
async function toggle(e: FsEntry) {
  open[e.path] = !open[e.path]
  if (open[e.path] && !kids[e.path]) await loadDir(e.path)
}
async function show(path: string) {
  const abs = path.startsWith('/') ? path : `${props.root.replace(/\/$/, '')}/${path}`
  loadingFile.value = true; err.value = ''; raw.value = false
  try { file.value = await api.fsRead(abs) } catch (e) { err.value = String(e); file.value = null }
  finally { loadingFile.value = false }
}
async function reload() {
  if (file.value) await show(file.value.path)
  else { for (const k of Object.keys(kids)) delete kids[k]; await loadDir(props.root); for (const p of Object.keys(open)) if (open[p]) await loadDir(p) }
}

watch(() => props.root, r => { file.value = null; for (const k of Object.keys(kids)) delete kids[k]; if (r) loadDir(r) }, { immediate: true })
watch(() => props.focus, f => { if (f) show(f) }, { immediate: true })

// files the bot read, wrote or edited this session (newest first)
const touched = computed(() => {
  void hive.transcriptTick[props.bot]
  const seen = new Map<string, { path: string; how: string }>()
  for (const it of hive.transcript(props.bot).items as any[]) {
    if (it.kind !== 'tool' || !it.input?.file_path) continue
    const how = it.name === 'Read' ? 'read' : it.name === 'Write' ? 'created' : 'edited'
    seen.delete(it.input.file_path)
    seen.set(it.input.file_path, { path: it.input.file_path, how })
  }
  return [...seen.values()].reverse().slice(0, 12)
})
// live: when the bot edits the open file, refresh it
watch(() => (hive.hookEvents[props.bot] ?? []).length, () => {
  const e = (hive.hookEvents[props.bot] ?? []).at(-1)
  if (file.value && e?.event === 'PostToolUse' && e.input?.file_path === file.value.path) show(file.value.path)
})

const rel = (p: string) => (p.startsWith(props.root) ? p.slice(props.root.length).replace(/^\//, '') : p)
const html = computed(() => (file.value?.text != null && isMarkdown(file.value.path) && !raw.value ? renderMarkdown(file.value.text) : ''))
const lines = computed(() => (file.value?.text ?? '').split('\n'))
const size = (n: number) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`)
const icon = (e: FsEntry) => (e.dir ? (open[e.path] ? '📂' : '📁') : isMarkdown(e.name) ? '📝' : isDocFile(e.name) ? '📄' : '⌨️')

// flatten the open part of the tree for rendering
const rows = computed(() => {
  const out: { e: FsEntry; depth: number }[] = []
  const walk = (dir: string, depth: number) => {
    for (const e of kids[dir] ?? []) {
      out.push({ e, depth })
      if (e.dir && open[e.path]) walk(e.path, depth + 1)
    }
  }
  walk(props.root, 0)
  return out
})
</script>

<template>
  <div class="h-full flex flex-col min-h-0">
    <!-- viewer -->
    <template v-if="file || loadingFile">
      <div class="shrink-0 flex items-center gap-2 px-3 h-10 border-b border-line">
        <button class="btn btn-ghost !px-2 !py-1 text-[12px]" @click="file = null">← Files</button>
        <div class="min-w-0 flex-1 truncate font-mono text-[11.5px] text-fg-2" :title="file?.path">{{ file ? rel(file.path) : '' }}</div>
        <button v-if="file?.text != null && isMarkdown(file.path)" class="btn btn-ghost !px-2 !py-1 text-[11.5px]" @click="raw = !raw">{{ raw ? 'Preview' : 'Source' }}</button>
        <button v-if="file && !isDocFile(file.path)" class="btn btn-ghost !px-2 !py-1 text-[11.5px]" title="See what changed" @click="emit('open-diff', file.path)">Diff</button>
        <button v-if="file" class="btn btn-ghost !px-2 !py-1" title="Open with the default app" @click="api.openPath(file.path)">↗</button>
        <button v-if="file" class="btn btn-ghost !px-2 !py-1" title="Reveal in Finder" @click="revealItemInDir(file.path)">📁</button>
      </div>
      <div v-if="err" class="m-3 text-[12px] text-bad">{{ err }}</div>
      <div v-if="loadingFile && !file" class="p-4 text-muted text-[12px]">Opening…</div>
      <div v-else-if="file" class="flex-1 min-h-0 overflow-auto">
        <div v-if="html" class="prose-hv selectable px-5 py-4 text-[13.5px]" v-html="html" />
        <div v-else-if="file.kind === 'image'" class="p-4 grid place-items-center"><img :src="file.data_url!" class="max-w-full rounded-lg border border-line" style="background: repeating-conic-gradient(#8881 0 25%, transparent 0 50%) 0 0 / 16px 16px" /></div>
        <table v-else-if="file.kind === 'text'" class="code selectable">
          <tr v-for="(l, i) in lines" :key="i"><td class="ln">{{ i + 1 }}</td><td class="tx">{{ l || ' ' }}</td></tr>
        </table>
        <div v-else class="p-6 text-center text-[12.5px] text-fg-2">
          {{ file.kind === 'too_large' ? 'This file is too large to show here.' : 'GhostTeam can’t show this kind of file.' }}
          <div class="mt-3"><button class="btn" @click="api.openPath(file.path)">Open with default app ↗</button></div>
        </div>
        <div class="px-4 py-2 text-[10.5px] text-muted border-t border-line">{{ size(file.size) }} · modified {{ ago(file.modified) }}</div>
      </div>
    </template>

    <!-- browser -->
    <template v-else>
      <div class="shrink-0 flex items-center gap-2 px-3 h-10 border-b border-line">
        <span>📁</span>
        <div class="min-w-0 flex-1 truncate font-mono text-[11.5px] text-fg-2" :title="root">{{ baseName(root) }}</div>
        <button class="btn btn-ghost !px-2 !py-1" title="Refresh" @click="reload">⟳</button>
        <button class="btn btn-ghost !px-2 !py-1" title="Reveal in Finder" @click="revealItemInDir(root)">↗</button>
      </div>
      <div class="flex-1 min-h-0 overflow-y-auto py-1">
        <div v-if="err" class="m-3 text-[12px] text-bad">{{ err }}</div>
        <template v-if="touched.length">
          <div class="label px-3 pt-2 pb-1">This session</div>
          <button v-for="t in touched" :key="t.path" class="row w-full" @click="show(t.path)">
            <span>{{ isMarkdown(t.path) ? '📝' : isDocFile(t.path) ? '📄' : '⌨️' }}</span>
            <span class="truncate">{{ baseName(t.path) }}</span>
            <span class="truncate text-muted font-mono text-[10.5px] flex-1 text-left">{{ rel(t.path).split('/').slice(0, -1).join('/') }}</span>
            <span class="text-[10.5px] text-muted">{{ t.how }}</span>
          </button>
          <div class="label px-3 pt-3 pb-1">Folder</div>
        </template>
        <div v-if="!rows.length && !err" class="px-3 py-2 text-[12px] text-muted">Empty folder.</div>
        <button v-for="{ e, depth } in rows" :key="e.path" class="row w-full" :style="{ paddingLeft: 12 + depth * 14 + 'px' }" @click="e.dir ? toggle(e) : show(e.path)">
          <span>{{ icon(e) }}</span>
          <span class="truncate flex-1 text-left" :class="e.dir ? 'text-fg' : 'text-fg-2'">{{ e.name }}</span>
          <span v-if="!e.dir" class="text-[10.5px] text-muted">{{ size(e.size) }}</span>
        </button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.row { display: flex; align-items: center; gap: 8px; padding: 4px 12px; font-size: 12.5px; text-align: left; border-radius: 6px; }
.row:hover { background: var(--hv-panel-2); }
.code { font-family: var(--font-mono, ui-monospace, monospace); font-size: 12px; line-height: 1.55; border-collapse: collapse; width: 100%; }
.ln { user-select: none; text-align: right; color: var(--hv-muted); padding: 0 10px 0 12px; vertical-align: top; width: 1%; white-space: nowrap; opacity: .6; }
.tx { white-space: pre-wrap; word-break: break-word; padding-right: 12px; color: var(--hv-fg); }
</style>
