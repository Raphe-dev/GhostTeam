<script setup lang="ts">
defineProps<{ size?: number; idle?: boolean }>()
</script>

<template>
  <span class="hv-orb" :class="{ 'is-idle': idle }" :style="{ width: (size ?? 22) + 'px', height: (size ?? 22) + 'px' }">
    <i /><i /><i />
  </span>
</template>
