<script setup lang="ts">
import { tip } from '@/lib/tip'
</script>

<template>
  <Teleport to="body">
    <Transition name="tip">
      <div v-if="tip.show" class="bubble" :style="{ left: tip.x + 'px', top: tip.y + 'px', '--c': tip.color || 'var(--hv-accent)' }">
        <div class="text-[12.5px] font-semibold leading-tight whitespace-nowrap">{{ tip.text }}</div>
        <div v-if="tip.sub" class="text-[11px] text-muted leading-tight whitespace-nowrap max-w-[220px] truncate">{{ tip.sub }}</div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.bubble { position: fixed; z-index: 80; transform: translateY(-50%); pointer-events: none; padding: 6px 11px 7px;
  border-radius: 13px 13px 13px 4px; background: var(--hv-panel); border: 1px solid var(--hv-line-2);
  box-shadow: 0 6px 20px rgba(0, 0, 0, .18), inset 3px 0 0 color-mix(in srgb, var(--c) 70%, transparent); }
/* the tail, pointing at the avatar */
.bubble::before { content: ''; position: absolute; left: -6px; bottom: 7px; width: 10px; height: 10px; background: var(--hv-panel);
  border-left: 1px solid var(--hv-line-2); border-bottom: 1px solid var(--hv-line-2); transform: rotate(45deg); border-bottom-left-radius: 3px; }
.tip-enter-active { transition: opacity .14s, transform .18s cubic-bezier(.3, 1.4, .5, 1); }
.tip-leave-active { transition: opacity .08s; }
.tip-enter-from { opacity: 0; transform: translate(-4px, -50%) scale(.92); }
.tip-leave-to { opacity: 0; }
</style>
