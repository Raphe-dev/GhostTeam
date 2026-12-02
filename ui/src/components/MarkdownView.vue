<script setup lang="ts">
import { computed } from 'vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { renderMarkdown } from '@/lib/markdown'
const props = defineProps<{ source: string }>()
const emit = defineEmits<{ (e: 'wikilink', target: string): void }>()
const html = computed(() => renderMarkdown(props.source))
function onClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest('a') as HTMLAnchorElement | null
  if (!a) return
  e.preventDefault()
  if (a.dataset.wikilink) emit('wikilink', a.dataset.wikilink)
  else if (a.href) openUrl(a.href)
}
</script>

<template>
  <div class="prose-hv selectable" v-html="html" @click="onClick" />
</template>
