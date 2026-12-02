<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { useHive } from '@/stores/hive'
import type { FeedItem } from '@/lib/api'
import BotAvatar from './BotAvatar.vue'
import MarkdownView from './MarkdownView.vue'
import { ago } from '@/lib/format'

const props = defineProps<{ items: FeedItem[]; rich?: boolean }>()
const hive = useHive()
const router = useRouter()
const list = computed(() => props.items.slice().reverse())
const icon: Record<string, string> = { update: '💬', approval: '✋', status: '●', report: '📄', message: '🧑', system: '⚙️' }
function go(f: FeedItem) {
  if (f.kind === 'report' && f.link) router.push({ name: 'vault', query: { file: f.link } })
  else if (f.bot && hive.botById(f.bot)) router.push({ name: 'bot', params: { id: f.bot } })
}
</script>

<template>
  <div>
    <div v-if="!list.length" class="py-8 text-center text-muted text-[12.5px]">Nothing yet — activity from your bots shows up here.</div>
    <TransitionGroup name="feed" tag="div" class="space-y-0.5">
      <div v-for="f in list" :key="f.id" class="flex gap-3 px-2 py-2 rounded-xl hover:bg-panel-2/60 cursor-pointer" @click="go(f)">
        <BotAvatar v-if="f.bot && hive.botById(f.bot)" :bot="f.bot" :size="28" still />
        <div v-else class="w-[26px] h-[26px] grid place-items-center rounded-full bg-panel-2 text-[12px]">{{ icon[f.kind] }}</div>
        <div class="min-w-0 flex-1">
          <div class="flex items-baseline gap-2">
            <span class="text-[12.5px] font-medium truncate">{{ f.title }}</span>
            <span class="text-[10.5px] text-muted ml-auto shrink-0">{{ ago(f.ts) }}</span>
          </div>
          <MarkdownView v-if="rich && f.body && (f.kind === 'update' || f.kind === 'message')" :source="f.body" class="mt-0.5 !text-[12.5px]" />
          <div v-else-if="f.body" class="text-[11.5px] text-muted line-clamp-2">{{ f.body }}</div>
        </div>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.feed-enter-active { transition: all .4s cubic-bezier(.2, .8, .2, 1); }
.feed-enter-from { opacity: 0; transform: translateY(-8px); }
</style>
