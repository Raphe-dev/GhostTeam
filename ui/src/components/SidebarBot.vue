<script setup lang="ts">
// One bot in the sidebar: avatar, name, what it's doing, unread badge.
import { useRoute } from 'vue-router'
import { useHive } from '@/stores/hive'
import type { Bot } from '@/lib/api'
import BotAvatar from './BotAvatar.vue'
import { STATUS_LABEL } from '@/lib/format'
import { hideTip, showTip } from '@/lib/tip'
import { onUnmounted } from 'vue'

const props = defineProps<{ b: Bot; dragging?: boolean; mini?: boolean }>()
const hive = useHive()
const route = useRoute()
function bubble(e: MouseEvent) {
  if (!props.mini) return
  const id = props.b.id
  const st = hive.statusOf(id)
  const sub = st === 'working' ? hive.statuses[id]?.detail || 'Working…'
    : st === 'needs_you' ? 'Needs you'
    : hive.unread[id] ? hive.unread[id].preview || 'New reply'
    : STATUS_LABEL[hive.shownStatus(id)]
  showTip(e.currentTarget as Element, props.b.profile.name, sub, props.b.profile.color)
}
onUnmounted(hideTip)
</script>

<template>
  <RouterLink :to="`/bot/${encodeURIComponent(b.id)}`" draggable="false"
    class="relative flex items-center gap-3 py-1 rounded-xl transition-colors select-none" @mouseenter="bubble" @mouseleave="hideTip" @pointerdown="hideTip"
    :class="[route.params.id === b.id ? 'bg-panel border border-line shadow-sm' : 'hover:bg-panel/60 border border-transparent', dragging ? 'opacity-35' : '', mini ? 'justify-center' : 'px-2']">
    <BotAvatar :bot="b.id" :size="44" class="-my-0.5 shrink-0" :class="mini ? '' : '-ml-0.5'" />
    <div v-if="!mini" class="min-w-0 flex-1">
      <div class="text-[13px] truncate" :class="hive.unread[b.id] ? 'font-semibold text-fg' : 'font-medium'">{{ b.profile.name }}</div>
      <div v-if="hive.statusOf(b.id) === 'working'" class="text-[11px] truncate hv-shimmer">{{ hive.statuses[b.id]?.detail || 'Working…' }}</div>
      <div v-else-if="hive.statusOf(b.id) === 'needs_you'" class="text-[11px] truncate text-warn">{{ hive.prompts[b.id]?.length ? 'Has a question for you' : 'Needs you' }}</div>
      <div v-else-if="hive.unread[b.id]" class="text-[11px] truncate text-fg-2" :title="hive.unread[b.id].preview">{{ hive.unread[b.id].preview || 'New reply' }}</div>
      <div v-else class="text-[11px] truncate text-muted">{{ STATUS_LABEL[hive.shownStatus(b.id)] }}</div>
    </div>
    <Transition name="badge">
      <span v-if="hive.unread[b.id]" class="unread" :class="mini ? 'absolute top-0 right-0' : ''" :title="`${hive.unread[b.id].n} new repl${hive.unread[b.id].n === 1 ? 'y' : 'ies'}`">{{ hive.unread[b.id].n > 9 ? '9+' : hive.unread[b.id].n }}</span>
    </Transition>
  </RouterLink>
</template>

<style scoped>
.unread { flex: none; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; display: grid; place-items: center;
  font-size: 10.5px; font-weight: 700; color: #fff; background: var(--hv-accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--hv-accent) 18%, transparent); }
.badge-enter-active { transition: transform .35s cubic-bezier(.3, 1.6, .5, 1), opacity .2s; }
.badge-leave-active { transition: transform .2s, opacity .2s; }
.badge-enter-from, .badge-leave-to { transform: scale(.3); opacity: 0; }
</style>
