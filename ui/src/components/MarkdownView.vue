<script setup lang="ts">
import { computed } from 'vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useRouter } from 'vue-router'
import { renderMarkdown } from '@/lib/markdown'
import { useHive } from '@/stores/hive'
const props = defineProps<{ source: string }>()
const emit = defineEmits<{ (e: 'wikilink', target: string): void }>()
const html = computed(() => renderMarkdown(props.source))
const router = useRouter()
const hive = useHive()
function onClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest('a') as HTMLAnchorElement | null
  if (!a) return
  e.preventDefault()
  const href = a.getAttribute('href') ?? ''
  if (a.dataset.wikilink) emit('wikilink', a.dataset.wikilink)
  // in-app links: `#/manager` routes, `#new-bot` / `#new-team` open the sidebar's create actions
  else if (href.startsWith('#/')) router.push(href.slice(1))
  else if (href === '#new-bot') hive.newBotTick++
  else if (href === '#new-team') hive.newTeamTick++
  else if (a.href) openUrl(a.href)
}
</script>

<template>
  <div class="prose-hv selectable" v-html="html" @click="onClick" />
</template>
