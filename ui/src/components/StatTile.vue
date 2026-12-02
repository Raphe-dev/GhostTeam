<script setup lang="ts">
defineProps<{ label: string; value: string | number; sub?: string; icon?: string; tone?: string; active?: boolean }>()
</script>

<template>
  <div class="hv-glow rounded-[16px]" :class="active ? 'is-on' : ''">
    <div class="card p-4 relative z-[2] h-full">
      <div class="flex items-center gap-2 label">{{ icon }} {{ label }}</div>
      <div class="mt-2 text-[26px] font-semibold tracking-tight tabular-nums" :style="tone ? { color: tone } : {}">{{ value }}</div>
      <div v-if="sub" class="text-[11.5px] text-muted mt-0.5">{{ sub }}</div>
    </div>
  </div>
</template>
