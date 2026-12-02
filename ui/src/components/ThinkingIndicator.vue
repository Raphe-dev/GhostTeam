<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import ThinkingOrb from './ThinkingOrb.vue'
import BotAvatar from './BotAvatar.vue'
import { THINKING_VERBS, elapsed } from '@/lib/format'
import { prettyToolName, toolIcon } from '@/lib/transcript'

const props = defineProps<{ bot?: string; since?: number; tool?: string | null; detail?: string | null; needsYou?: boolean; starting?: boolean; color?: string; continuing?: boolean; ccVerb?: string | null; tokens?: string | null; writing?: boolean }>()
const emit = defineEmits<{ (e: 'terminal'): void }>()

const now = ref(Date.now())
const verbIdx = ref(Math.floor(Math.random() * THINKING_VERBS.length))
let t1: number, t2: number
onMounted(() => {
  t1 = window.setInterval(() => (now.value = Date.now()), 1000)
  t2 = window.setInterval(() => (verbIdx.value = (verbIdx.value + 1) % THINKING_VERBS.length), 2600)
})
onUnmounted(() => { clearInterval(t1); clearInterval(t2) })

// Claude Code's own word for what it's doing, when we can read it from its screen
const verb = computed(() => (props.ccVerb ? props.ccVerb.replace(/…$/, '') : THINKING_VERBS[verbIdx.value]))
const time = computed(() => (props.since ? elapsed(props.since, now.value) : ''))
</script>

<template>
  <div class="flex items-start gap-3" :class="continuing ? 'pt-0.5' : 'pt-1'">
    <div v-if="bot" class="w-7 shrink-0 flex justify-center">
      <BotAvatar v-if="!writing" :bot="bot" :size="34" class="-mt-1.5" :halo="false" />
    </div>
    <ThinkingOrb v-else :size="26" class="mt-0.5" />
    <div class="min-w-0 flex-1">
      <template v-if="needsYou">
        <div class="flex items-center gap-2 text-[13px] font-medium text-warn">
          <span class="hv-dot needs_you" style="background:#e5c07b" /> Waiting for you
          <span class="text-muted font-normal">· {{ time }}</span>
        </div>
        <div class="mt-1 text-[12.5px] text-fg-2">{{ detail || 'Claude needs a decision in the terminal.' }}</div>
        <div class="mt-2">
          <button class="btn !py-1" @click="emit('terminal')">Answer →</button>
        </div>
      </template>
      <template v-else>
        <div class="flex items-center gap-2 text-[13px] min-h-[22px]">
          <Transition name="verb" mode="out-in" type="transition">
            <span :key="starting ? 'start' : verb" class="hv-shimmer font-medium">{{ starting ? 'Starting Claude Code' : verb }}…</span>
          </Transition>
          <span class="text-muted text-[11.5px] tabular-nums">{{ time }}</span>
          <Transition name="verb"><span v-if="tokens" class="text-muted text-[11.5px] tabular-nums">· ↓ {{ tokens }} tokens</span></Transition>
        </div>
                <Transition name="verb" mode="out-in" type="transition">
          <div v-if="tool" :key="tool + (detail ?? '')" class="mt-1 flex items-center gap-1.5 text-[12px] text-fg-2 min-w-0">
            <span>{{ toolIcon(tool) }}</span>
            <span class="font-medium">{{ prettyToolName(tool) }}</span>
            <span v-if="detail" class="truncate font-mono text-[11.5px] text-muted">{{ detail }}</span>
            <span class="hv-dots text-muted ml-1"><span /><span /><span /></span>
          </div>
        </Transition>
      </template>
    </div>
  </div>
</template>

<style scoped>
.verb-enter-active, .verb-leave-active { transition: opacity .25s, transform .25s; }
.verb-enter-from { opacity: 0; transform: translateY(5px); }
.verb-leave-to { opacity: 0; transform: translateY(-5px); }
.hv-shimmer { display: inline-block; }
</style>
