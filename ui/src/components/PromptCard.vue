<script setup lang="ts">
// A bot is waiting on you: a permission request (Allow / Deny) or a multiple-choice question.
// Answers go back through Claude Code's PermissionRequest hook, so nothing is typed into the terminal.
import { computed, reactive, ref } from 'vue'
import { api, type Decision, type Prompt } from '@/lib/api'
import { useHive } from '@/stores/hive'
import BotAvatar from './BotAvatar.vue'
import MiniDiff from './MiniDiff.vue'

const props = defineProps<{ prompt: Prompt; name?: string }>()
const emit = defineEmits<{ (e: 'terminal'): void }>()
const hive = useHive()
const busy = ref(false)
const err = ref('')
const noting = ref(false)
const note = ref('')

const p = computed(() => props.prompt)
const isQuestion = computed(() => p.value.tool === 'AskUserQuestion')
const questions = computed<any[]>(() => (isQuestion.value ? p.value.input?.questions ?? [] : []))
const picks = reactive<Record<number, string[]>>({})
const other = reactive<Record<number, string>>({})
const otherOpen = reactive<Record<number, boolean>>({})

const verb = computed(() => {
  const t = p.value.tool
  if (t === 'Bash') return 'wants to run a command'
  if (t === 'Edit' || t === 'MultiEdit') return 'wants to edit a file'
  if (t === 'Write') return 'wants to create a file'
  if (t === 'NotebookEdit') return 'wants to edit a notebook'
  if (t === 'WebFetch') return 'wants to open a web page'
  if (t === 'WebSearch') return 'wants to search the web'
  if (t === 'ExitPlanMode') return 'has a plan ready for you'
  if (t.startsWith('mcp__')) return `wants to use ${t.split('__').slice(1).join(' › ')}`
  return `wants to use ${t}`
})
const isEdit = computed(() => ['Edit', 'MultiEdit', 'Write'].includes(p.value.tool))
const file = computed(() => p.value.input?.file_path ?? p.value.input?.notebook_path)
const other_json = computed(() => {
  const s = JSON.stringify(p.value.input, null, 2)
  return s.length > 1500 ? s.slice(0, 1500) + '\n…' : s
})

async function decide(d: Decision) {
  busy.value = true; err.value = ''
  try {
    await api.answerPrompt(p.value.id, d)
    hive.dropPrompt(p.value.id, p.value.bot)
  } catch (e) { err.value = String(e); busy.value = false }
}
const allow = () => decide({ behavior: 'allow' })
// Claude Code suggests rules like Bash(npm test:*). GhostTeam keeps them for this session only:
// nothing is written to the project's or your settings files.
const rules = computed(() => (p.value.suggestions ?? []).filter(s => s?.type === 'addRules' && s.behavior === 'allow'))
const ruleLabel = computed(() => {
  const r = rules.value.flatMap(s => s.rules ?? [])[0]
  if (!r) return ''
  const c = r.ruleContent ? String(r.ruleContent) : ''
  return c ? (c.length > 38 ? c.slice(0, 37) + '…' : c) : r.toolName
})
const allowAlways = () => decide({ behavior: 'allow', updatedPermissions: rules.value.map(s => ({ ...s, destination: 'session' })) })
const deny = () => decide({ behavior: 'deny', message: note.value.trim() || 'The user declined this. Ask them how to proceed.' })
async function toTerminal() { await decide(null); emit('terminal') }

// ── questions ──
function toggle(qi: number, label: string, multi: boolean) {
  const cur = picks[qi] ?? []
  picks[qi] = multi ? (cur.includes(label) ? cur.filter(x => x !== label) : [...cur, label]) : [label]
  if (!multi) otherOpen[qi] = false
  // a single single-choice question answers on click
  if (!multi && questions.value.length === 1) submit()
}
function answerOf(qi: number) {
  const o = otherOpen[qi] && other[qi]?.trim() ? [other[qi].trim()] : []
  return [...(picks[qi] ?? []), ...o].join(', ')
}
const complete = computed(() => questions.value.every((_, i) => answerOf(i)))
function submit() {
  if (!complete.value) return
  const answers: Record<string, string> = {}
  questions.value.forEach((q, i) => (answers[q.question] = answerOf(i)))
  decide({ behavior: 'allow', updatedInput: { ...p.value.input, answers } })
}
</script>

<template>
  <div class="hv-glow is-soft is-on is-amber rounded-2xl">
    <div class="relative z-[2] card !rounded-2xl p-4">
      <div class="flex items-start gap-3">
        <BotAvatar :bot="p.bot" :size="40" mood="alert" :halo="false" class="-mt-1 -ml-1" />
        <div class="flex-1 min-w-0">
          <div class="text-[13px]"><span class="font-semibold">{{ name ?? p.bot }}</span> <span class="text-fg-2">{{ isQuestion ? 'has a question for you' : verb }}</span></div>

          <!-- question -->
          <div v-if="isQuestion" class="mt-2.5 space-y-4">
            <div v-for="(q, qi) in questions" :key="qi">
              <div class="flex items-center gap-2">
                <span v-if="q.header" class="chip !text-[10.5px] !py-0">{{ q.header }}</span>
                <span v-if="q.multiSelect" class="text-[10.5px] text-muted">pick any</span>
              </div>
              <div class="mt-1.5 text-[14px] font-medium leading-snug">{{ q.question }}</div>
              <div class="mt-2 grid gap-1.5" :class="(q.options?.length ?? 0) > 2 ? 'sm:grid-cols-2' : 'grid-cols-2'">
                <button v-for="(o, oi) in q.options" :key="oi" class="opt" :class="{ on: picks[qi]?.includes(o.label) }" :disabled="busy"
                        @click="toggle(qi, o.label, !!q.multiSelect)">
                  <span class="key">{{ Number(oi) + 1 }}</span>
                  <span class="min-w-0">
                    <span class="block text-[13px] font-medium">{{ o.label }}</span>
                    <span v-if="o.description" class="block text-[11.5px] text-muted leading-snug mt-0.5">{{ o.description }}</span>
                  </span>
                </button>
                <button v-if="!otherOpen[qi]" class="opt" :disabled="busy" @click="otherOpen[qi] = true; picks[qi] = q.multiSelect ? picks[qi] ?? [] : []">
                  <span class="key">✎</span><span class="text-[13px] text-fg-2">Something else…</span>
                </button>
                <input v-else v-model="other[qi]" class="input !text-[13px]" placeholder="Type your answer" autofocus
                       @keydown.enter="questions.length === 1 ? submit() : null" />
              </div>
            </div>
            <div v-if="questions.length > 1 || questions.some(q => q.multiSelect) || Object.values(otherOpen).some(Boolean)" class="flex items-center gap-2">
              <button class="btn btn-primary" :disabled="!complete || busy" @click="submit">Send answer{{ questions.length > 1 ? 's' : '' }}</button>
              <button class="btn btn-ghost" :disabled="busy" @click="deny">Skip</button>
            </div>
          </div>

          <!-- permission -->
          <template v-else>
            <div v-if="p.tool === 'Bash'" class="mt-2">
              <div v-if="p.input?.description" class="text-[12px] text-muted mb-1">{{ p.input.description }}</div>
              <pre class="code selectable">$ {{ p.input?.command }}</pre>
            </div>
            <div v-else-if="isEdit" class="mt-2">
              <div class="font-mono text-[11.5px] text-fg-2 truncate mb-1" :title="file">{{ file }}</div>
              <div class="rounded-lg border border-line overflow-hidden"><MiniDiff :name="p.tool" :input="p.input" :max="14" /></div>
            </div>
            <div v-else-if="p.tool === 'WebFetch' || p.tool === 'WebSearch'" class="mt-2 font-mono text-[12px] text-info break-all">{{ p.input?.url ?? p.input?.query }}</div>
            <div v-else-if="p.tool === 'ExitPlanMode'" class="mt-2 text-[12.5px] text-fg-2 whitespace-pre-wrap max-h-60 overflow-y-auto selectable">{{ p.input?.plan }}</div>
            <details v-else class="mt-2 text-[11.5px]">
              <summary class="cursor-pointer text-muted">{{ p.summary || 'Details' }}</summary>
              <pre class="code mt-1">{{ other_json }}</pre>
            </details>

            <div v-if="noting" class="mt-3 flex gap-2">
              <input v-model="note" class="input !text-[13px]" placeholder="Tell it what to do instead…" autofocus @keydown.enter="deny" @keydown.esc="noting = false" />
              <button class="btn" :disabled="busy" @click="deny">Send</button>
            </div>
            <div v-else class="mt-3 flex flex-wrap items-center gap-2">
              <button class="btn btn-primary" :disabled="busy" @click="allow">✓ {{ p.tool === 'ExitPlanMode' ? 'Approve plan' : 'Allow' }}</button>
              <button v-if="rules.length" class="btn" :disabled="busy" :title="`Don't ask again for this until the session ends`" @click="allowAlways">
                Always allow <span v-if="ruleLabel" class="font-mono text-[11px] text-muted max-w-[220px] truncate">{{ ruleLabel }}</span>
              </button>
              <button class="btn" :disabled="busy" @click="deny">Deny</button>
              <button class="btn btn-ghost" :disabled="busy" @click="noting = true">Deny & explain…</button>
            </div>
          </template>

          <div class="mt-3 flex items-center gap-3 text-[11px] text-muted">
            <span v-if="err" class="text-bad">{{ err }}</span>
            <div class="flex-1" />
            <button class="hover:text-fg" :disabled="busy" title="Claude Code's own prompt has a few more options" @click="toTerminal">Answer in terminal →</button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.code { font-family: var(--font-mono, ui-monospace, monospace); font-size: 12px; background: var(--hv-bg-2); border: 1px solid var(--hv-line); border-radius: 10px; padding: 8px 10px; white-space: pre-wrap; word-break: break-all; max-height: 220px; overflow-y: auto; }
.opt {
  display: flex; align-items: flex-start; gap: 10px; text-align: left; padding: 9px 11px; border-radius: 12px;
  border: 1px solid var(--hv-line); background: var(--hv-panel-2); transition: border-color .15s, background .15s, transform .12s;
}
.opt:hover:not(:disabled) { border-color: var(--hv-line-2); transform: translateY(-1px); }
.opt.on { border-color: var(--hv-accent); background: color-mix(in srgb, var(--hv-accent) 14%, var(--hv-panel-2)); }
.key { flex: none; width: 20px; height: 20px; border-radius: 6px; display: grid; place-items: center; font-size: 11px; color: var(--hv-muted); border: 1px solid var(--hv-line-2); margin-top: 1px; }
.opt.on .key { background: var(--hv-accent); border-color: var(--hv-accent); color: white; }
</style>
