<script setup lang="ts">
// A bot on Mission Control: who it is, what it's doing right now, start / open.
import { useHive } from '@/stores/hive'
import type { Bot } from '@/lib/api'
import BotAvatar from './BotAvatar.vue'
import StatusPill from './StatusPill.vue'
import { elapsed, modelShort } from '@/lib/format'
import { computed } from 'vue'

const props = defineProps<{ b: Bot; now: number }>()
const emit = defineEmits<{ (e: 'open', id: string): void }>()
const hive = useHive()
// only folders you chose: a bot without a working folder runs in its own vault folder, which isn't worth a chip
const norm = (s: string) => s.replace(/\/+$/, '')
const folders = computed(() => {
  const own = norm(props.b.dir)
  const cwd = norm(props.b.resolved_cwd)
  const list = cwd && cwd !== own ? [cwd] : []
  for (const d of props.b.profile.add_dirs ?? []) if (d && norm(d) !== own && !list.includes(norm(d))) list.push(norm(d))
  return list
})
</script>

<template>
<div class="hv-glow rounded-[16px]"
     :class="{ 'is-on': hive.statusOf(b.id) === 'working', 'is-on is-amber': hive.statusOf(b.id) === 'needs_you' }">
  <div class="card relative z-[2] p-4 h-full flex flex-col cursor-pointer hover:border-line-2 transition overflow-hidden" @click="emit('open', b.id)">
    <div v-if="hive.statusOf(b.id) === 'working'" class="hv-scanbar absolute inset-x-0 top-0" />
    <div class="flex items-start gap-3">
      <BotAvatar :bot="b.id" :size="60" class="-mt-1 -ml-1" />
      <div class="min-w-0 flex-1">
        <div class="font-semibold text-[14px] truncate">{{ b.profile.name }}</div>
        <StatusPill :status="hive.shownStatus(b.id)" />
      </div>
      <span v-if="hive.unread[b.id]" class="chip !bg-accent !text-white !border-transparent font-semibold">{{ hive.unread[b.id].n }} new</span>
      <span v-if="b.profile.orchestrator" class="chip">lead</span>
    </div>
    <div class="mt-3 text-[12px] text-fg-2 line-clamp-2 min-h-[34px]">{{ b.profile.role }}</div>
    <div class="mt-3 min-h-[34px] text-[11.5px]">
      <template v-if="hive.statusOf(b.id) === 'working'">
        <div class="hv-shimmer truncate font-medium">{{ hive.statuses[b.id]?.detail || 'Thinking…' }}</div>
        <div class="text-muted tabular-nums">for {{ elapsed(hive.statuses[b.id]?.since ?? now, now) }}</div>
      </template>
      <template v-else-if="hive.statusOf(b.id) === 'needs_you'">
        <div class="text-warn truncate">{{ hive.statuses[b.id]?.detail || 'Needs a decision' }}</div>
      </template>
      <template v-else>
        <div class="flex gap-1.5 flex-wrap">
          <span v-if="b.profile.model" class="chip">◆ {{ modelShort(b.profile.model) }}</span>
          <span v-if="b.profile.chrome" class="chip">🌐</span>
          <span v-for="(f, i) in folders" :key="f" class="chip font-mono truncate max-w-[140px]" :title="i === 0 && f === norm(b.resolved_cwd) ? `Works in ${f}` : `Also has access to ${f}`">📁 {{ f.split('/').pop() }}</span>
        </div>
      </template>
    </div>
  </div>
</div>
</template>
