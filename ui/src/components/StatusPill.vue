<script setup lang="ts">
import { STATUS_COLOR, STATUS_LABEL } from '@/lib/format'
defineProps<{ status: string; compact?: boolean }>()
</script>

<template>
  <span class="inline-flex items-center gap-1.5 text-[11px] font-medium" :style="{ color: STATUS_COLOR[status] }">
    <span class="hv-dot" :class="status" :style="{ background: STATUS_COLOR[status] }" />
    <span v-if="!compact">{{ STATUS_LABEL[status] ?? status }}</span>
  </span>
</template>
