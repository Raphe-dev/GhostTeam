<script setup lang="ts">
import { computed, ref } from 'vue'
import { compact } from '@/lib/format'
const props = defineProps<{ items: { label: string; value: number; color?: string; sub?: string }[]; format?: (n: number) => string }>()
const emit = defineEmits<{ (e: 'pick', label: string): void }>()
const max = computed(() => Math.max(1, ...props.items.map(i => i.value)))
const hover = ref<string | null>(null)
const COLORS = ['#c678dd', '#61afef', '#98c379', '#e06c75', '#e5c07b']
</script>

<template>
  <div class="space-y-1.5">
    <div v-for="(it, i) in items" :key="it.label" class="group cursor-pointer transition-opacity duration-200"
         :class="hover && hover !== it.label ? 'opacity-40' : ''"
         @mouseenter="hover = it.label" @mouseleave="hover = null" @click="emit('pick', it.label)">
      <div class="flex items-baseline gap-2 text-[12px]">
        <span class="truncate flex-1" :title="it.label">{{ it.label }}</span>
        <span v-if="it.sub" class="text-muted text-[10.5px]">{{ it.sub }}</span>
        <span class="tabular-nums text-fg-2">{{ (format ?? compact)(it.value) }}</span>
      </div>
      <div class="h-1.5 mt-1 rounded-full bg-panel-2 overflow-hidden">
        <div class="h-full rounded-full transition-all duration-700" :style="{ width: (it.value / max) * 100 + '%', background: it.color ?? COLORS[i % COLORS.length] }" />
      </div>
    </div>
  </div>
</template>
