<script setup lang="ts">
import { computed, ref } from 'vue'
import { api, type Approval } from '@/lib/api'
import { useHive } from '@/stores/hive'
import BotAvatar from './BotAvatar.vue'
import MarkdownView from './MarkdownView.vue'
import { ago } from '@/lib/format'

const props = defineProps<{ a: Approval }>()
const hive = useHive()
const editing = ref(false)
const body = ref(props.a.body)
const busy = ref(false)
const err = ref('')
const target = computed(() => hive.botById(props.a.bot))
const from = computed(() => hive.botById(props.a.from))
const verb = computed(() => ({ start_bot: 'wants to start', send_message: 'wants to message', create_bot: 'wants to create' })[props.a.kind])

async function resolve(approve: boolean) {
  busy.value = true; err.value = ''
  try { await api.resolveApproval(props.a.id, approve, editing.value ? body.value : undefined) } catch (e) { err.value = String(e) }
  busy.value = false
}
</script>

<template>
  <div class="hv-pop hv-glow rounded-[16px]" :class="a.status === 'pending' ? 'is-on is-amber' : 'opacity-75'">
    <div class="card relative z-[2]">
      <div class="flex items-center gap-2.5 px-4 pt-3.5">
        <BotAvatar :bot="from?.id" :name="a.from" :size="30" />
        <div class="text-[12.5px] min-w-0 flex-1">
          <span class="font-semibold">{{ a.from }}</span> <span class="text-muted">{{ verb }}</span>
          <span class="font-semibold"> {{ target?.profile.avatar ?? (a.kind === 'create_bot' ? a.extra?.avatar : '') }} {{ a.bot }}</span>
        </div>
        <span class="text-[10.5px] text-muted">{{ ago(a.ts) }}</span>
        <span v-if="a.status !== 'pending'" class="chip" :class="a.status === 'approved' ? '!text-ok' : '!text-bad'">{{ a.status }}</span>
      </div>
      <div class="px-4 py-3">
        <textarea v-if="editing" v-model="body" rows="8" class="input font-mono !text-[12px] resize-y" />
        <div v-else class="max-h-56 overflow-y-auto rounded-lg bg-panel-2 border border-line p-3">
          <div v-if="a.kind === 'create_bot'" class="text-[12px] text-fg-2 mb-2">Role: {{ a.extra?.role }} · Model: {{ a.extra?.model ?? 'sonnet' }}<template v-if="a.extra?.team"> · Team: {{ a.extra.team }}</template></div>
          <MarkdownView :source="a.body" />
        </div>
        <div v-if="err" class="mt-2 text-bad text-[12px]">{{ err }}</div>
      </div>
      <div v-if="a.status === 'pending'" class="flex items-center gap-2 px-4 pb-3.5">
        <button class="btn btn-primary" :disabled="busy" @click="resolve(true)">✓ Approve{{ editing ? ' edited' : '' }}</button>
        <button v-if="a.kind !== 'create_bot'" class="btn" @click="editing = !editing">{{ editing ? 'Preview' : '✎ Edit' }}</button>
        <button class="btn btn-ghost btn-danger" :disabled="busy" @click="resolve(false)">Deny</button>
        <div class="flex-1" />
        <span class="text-[11px] text-muted">{{ a.kind === 'start_bot' ? (hive.sessions[a.bot]?.alive ? 'Sends as its next message' : 'Starts a new session') : '' }}</span>
      </div>
    </div>
  </div>
</template>
