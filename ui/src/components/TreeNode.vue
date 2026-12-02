<script setup lang="ts">
import { ref } from 'vue'
import type { Entry } from '@/lib/api'
const props = defineProps<{ e: Entry; sel: string | null; depth?: number; open?: boolean }>()
const emit = defineEmits<{ (e: 'pick', p: Entry): void }>()
const expanded = ref(props.open ?? (props.depth ?? 0) < 1)
const icon = (n: string) => /\.md$/.test(n) ? '📝' : /\.pdf$/i.test(n) ? '📕' : /\.(png|jpe?g|gif|webp|svg)$/i.test(n) ? '🖼️' : /\.(csv|tsv)$/i.test(n) ? '📊' : /\.(ts|js|rs|py|go|json|toml|ya?ml|sh|vue|css|html)$/i.test(n) ? '📄' : '📎'
</script>

<template>
  <div>
    <button class="w-full flex items-center gap-1.5 py-[3px] pr-2 rounded-md text-left text-[12.5px] hover:bg-panel-2/70"
            :class="sel === e.path ? 'bg-panel-2 text-fg' : 'text-fg-2'" :style="{ paddingLeft: 6 + (depth ?? 0) * 12 + 'px' }"
            @click="e.dir ? (expanded = !expanded) : emit('pick', e)">
      <span v-if="e.dir" class="w-3 text-muted text-[9px] transition-transform" :class="expanded ? 'rotate-90' : ''">▶</span>
      <span class="text-[12px]">{{ e.dir ? (expanded ? '📂' : '📁') : icon(e.name) }}</span>
      <span class="truncate">{{ e.dir ? e.name : e.name.replace(/\.md$/, '') }}</span>
    </button>
    <div v-if="e.dir && expanded">
      <TreeNode v-for="c in e.children" :key="c.path" :e="c" :sel="sel" :depth="(depth ?? 0) + 1" @pick="x => emit('pick', x)" />
    </div>
  </div>
</template>
