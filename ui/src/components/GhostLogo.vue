<script setup lang="ts">
// GhostTeam's mark: a big gradient ghost with two smaller ghosts peeking out behind it.
// Same artwork as the app icon (scripts/make-icon.mjs); keep them in sync. The crew bobs while any bot is working.
defineProps<{ size?: number; active?: boolean }>()
const GHOST = 'M17 48 A33 33 0 0 1 83 48 V85 Q77.5 94 71.5 86.5 Q66 79 60.5 86.5 Q55 94 50 86.5 Q45 79 39.5 86.5 Q34 94 28.5 86.5 Q23 79 17 85 Z'
const MAIN = 'translate(50 26) scale(.9) translate(-50 -15)'
const LEFT = 'translate(19 17) rotate(-10) scale(.47) translate(-50 -15)'
const RIGHT = 'translate(81 17) rotate(10) scale(.47) translate(-50 -15)'
</script>

<template>
  <svg :width="size ?? 28" :height="size ?? 28" viewBox="0 0 100 100" class="ghost-logo" :class="{ active }">
    <defs>
      <linearGradient id="gl-main" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#c678dd" /><stop offset=".55" stop-color="#61afef" /><stop offset="1" stop-color="#98c379" />
      </linearGradient>
      <linearGradient id="gl-left" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#d48ee8" /><stop offset="1" stop-color="#8a63d2" />
      </linearGradient>
      <linearGradient id="gl-right" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#b3dc8f" /><stop offset="1" stop-color="#4aa9b8" />
      </linearGradient>
      <mask id="gl-cut" maskUnits="userSpaceOnUse" x="-20" y="-20" width="140" height="140">
        <rect x="-20" y="-20" width="140" height="140" fill="#fff" />
        <g class="main"><path :d="GHOST" :transform="MAIN" fill="#000" stroke="#000" stroke-width="6" stroke-linejoin="round" /></g>
      </mask>
    </defs>
    <g mask="url(#gl-cut)" opacity=".92">
      <g class="back left"><g :transform="LEFT">
        <path :d="GHOST" fill="url(#gl-left)" />
        <ellipse cx="38" cy="48" rx="6.5" ry="8.5" fill="#15151f" /><ellipse cx="62" cy="48" rx="6.5" ry="8.5" fill="#15151f" />
      </g></g>
      <g class="back right"><g :transform="RIGHT">
        <path :d="GHOST" fill="url(#gl-right)" />
        <ellipse cx="38" cy="48" rx="6.5" ry="8.5" fill="#15151f" /><ellipse cx="62" cy="48" rx="6.5" ry="8.5" fill="#15151f" />
      </g></g>
    </g>
    <g class="main"><g :transform="MAIN">
      <path :d="GHOST" fill="url(#gl-main)" />
      <ellipse class="eye" cx="38" cy="48" rx="6.5" ry="8.5" fill="#15151f" />
      <ellipse class="eye" cx="62" cy="48" rx="6.5" ry="8.5" fill="#15151f" />
      <circle cx="40" cy="45" r="2.2" fill="#fff" opacity=".9" />
      <circle cx="64" cy="45" r="2.2" fill="#fff" opacity=".9" />
      <path d="M44 62 Q50 67 56 62" fill="none" stroke="#15151f" stroke-width="3.5" stroke-linecap="round" />
    </g></g>
  </svg>
</template>

<style scoped>
.ghost-logo { overflow: visible; }
.ghost-logo .main, .ghost-logo .back { transform-origin: 50% 60%; }
.ghost-logo .eye { transform-box: fill-box; transform-origin: center; animation: gl-blink 5s infinite; }
.ghost-logo.active .main { animation: gl-bob 1.8s ease-in-out infinite; }
.ghost-logo.active .back.left { animation: gl-float 2.2s ease-in-out infinite; }
.ghost-logo.active .back.right { animation: gl-float 2.2s ease-in-out -1.1s infinite; }
.ghost-logo.active { animation: hv-hue 8s linear infinite; }
@keyframes gl-bob { 0%, 100% { transform: translateY(0) rotate(-3deg); } 50% { transform: translateY(-7px) rotate(3deg); } }
@keyframes gl-float { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-4px); } }
@keyframes gl-blink { 0%, 94%, 100% { transform: scaleY(1); } 97% { transform: scaleY(.1); } }
</style>
