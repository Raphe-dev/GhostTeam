<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { api, type Bot, type BotProfile } from '@/lib/api'
import BotCharacter from './BotCharacter.vue'
import { ACCESSORIES, BODY_PICKER, BOT_COLORS, EYES, MOODS, normalizeLook, randomLook, type Look, type Mood } from '@/lib/character'

const props = defineProps<{ bot?: Bot | null }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved', b: Bot): void; (e: 'deleted'): void }>()
const isNew = computed(() => !props.bot)

const p = reactive<BotProfile>(props.bot ? JSON.parse(JSON.stringify(props.bot.profile)) : {
  name: '', role: '', avatar: '👻', color: BOT_COLORS[Math.floor(Math.random() * BOT_COLORS.length)], model: 'sonnet', effort: 'medium',
  permission_mode: 'default', chrome: false, orchestrator: false, cwd: null, projects: [],
})
// a new bot starts as a ghost, with a random face and accessory
const look = reactive<Look>(isNew.value ? { ...randomLook(), body: 'ghost' } : normalizeLook(p.character, p.name || String(Math.random())))
const description = ref(props.bot?.description ?? '')
const claudeMd = ref(isNew.value ? '# You are {{name}}\n\nDescribe who this bot is, what it is responsible for and how it should work.\n' : '')
const err = ref('')
const busy = ref(false)
const tab = ref<'look' | 'brain'>('look')
const mood = ref<Mood>('idle')
const stage = ref<InstanceType<typeof BotCharacter>>()

const EMOJI = ['🤖', '🛠️', '🔍', '🔭', '📡', '🧭', '🧪', '🎨', '📝', '🧠', '🛡️', '📊', '👻', '🦉', '⚙️', '🚀']
const LABEL: Record<string, string> = {
  round: 'Round', boxy: 'Boxy', capsule: 'Capsule', cloud: 'Cloud', dome: 'Dome', ghost: 'Ghost', hex: 'Hex', tv: 'TV', bean: 'Bean', egg: 'Egg',
  dots: 'Dots', oval: 'Oval', pixel: 'Pixel', visor: 'Visor', line: 'Line', flat: 'Flat', sleepy: 'Sleepy', big: 'Big', heart: 'Heart', star: 'Star',
  antenna: 'Antenna', twin: 'Twin', ears: 'Ears', sprout: 'Sprout', headset: 'Headset', glasses: 'Glasses', none: 'None',
}

function surprise() {
  Object.assign(look, randomLook())
  p.color = BOT_COLORS[Math.floor(Math.random() * BOT_COLORS.length)]
  mood.value = 'happy'
  setTimeout(() => mood.value === 'happy' && (mood.value = 'idle'), 1600)
}
function pick<K extends keyof Look>(k: K, v: Look[K]) {
  look[k] = v
  stage.value?.poke()
}
const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') emit('close') }
onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => window.removeEventListener('keydown', onKey))
// vertical wheel scrolls the picker rows sideways; keep the chosen option in view
function hwheel(e: WheelEvent) {
  const el = e.currentTarget as HTMLElement
  if (Math.abs(e.deltaX) > Math.abs(e.deltaY) || el.scrollWidth <= el.clientWidth) return
  const atEnd = e.deltaY > 0 ? el.scrollLeft + el.clientWidth >= el.scrollWidth - 1 : el.scrollLeft <= 0
  if (atEnd) return
  e.preventDefault()
  el.scrollLeft += e.deltaY
}
onMounted(() => requestAnimationFrame(() =>
  document.querySelectorAll('.hscroll .opt.on').forEach(o => o.scrollIntoView({ inline: 'center', block: 'nearest' }))))
async function pickFolder() {
  const d = await open({ directory: true, multiple: false })
  if (typeof d === 'string') p.cwd = d
}
// delete = move to Archive/Bots/ (two clicks; the Orchestrator can't be deleted)
const confirmDelete = ref(false)
async function remove() {
  if (!confirmDelete.value) { confirmDelete.value = true; setTimeout(() => (confirmDelete.value = false), 4000); return }
  busy.value = true; err.value = ''
  try { await api.deleteBot(props.bot!.id); emit('deleted'); emit('close') } catch (e) { err.value = String(e); busy.value = false; confirmDelete.value = false }
}
async function save() {
  err.value = ''
  if (!p.name.trim()) { err.value = 'Give your bot a name'; tab.value = 'brain'; return }
  busy.value = true
  const profile = { ...p, name: p.name.trim(), character: { ...look } }
  try {
    const b = isNew.value
      ? await api.createBot(profile, description.value, claudeMd.value.replace(/\{\{name\}\}/g, profile.name))
      : await api.saveBot(props.bot!.id, profile, description.value)
    mood.value = 'happy'
    setTimeout(() => { emit('saved', b); emit('close') }, 700)
  } catch (e) { err.value = String(e); busy.value = false }
}
</script>

<template>
  <div class="fixed inset-0 z-50 grid place-items-center bg-black/50 backdrop-blur-sm" @mousedown.self="emit('close')">
    <div class="card w-[960px] max-w-[94vw] h-[640px] max-h-[90vh] overflow-hidden flex hv-pop">
      <!-- stage -->
      <div class="stage w-[380px] shrink-0 relative flex flex-col items-center justify-center border-r border-line" :style="{ '--c': p.color }">
        <div class="absolute top-4 left-5 label">{{ isNew ? 'Build a bot' : 'Edit bot' }}</div>
        <button class="absolute top-3 right-4 btn btn-ghost !py-1 text-[12px]" @click="surprise">🎲 Surprise me</button>
        <div class="floor" />
        <div class="relative">
          <BotCharacter ref="stage" :look="look" :color="p.color" :size="190" :mood="mood" />
        </div>
        <div class="mt-5 text-center relative">
          <div class="flex items-center justify-center gap-1.5">
            <input v-model="p.name" class="name-edit text-[18px] font-semibold tracking-tight" placeholder="Unnamed bot" maxlength="40"
                   :size="Math.max(6, (p.name || 'Unnamed bot').length)" title="Click to rename" />
            <span class="text-[15px]">{{ p.avatar }}</span>
          </div>
          <div class="text-[12px] text-muted max-w-[280px] truncate">{{ p.role || 'What does it do?' }}</div>
        </div>
        <div class="mt-5 flex flex-wrap justify-center gap-1.5 px-6 relative">
          <button v-for="m in MOODS" :key="m.id" class="chip !py-1 !px-2.5 transition" :class="mood === m.id ? '!border-accent !text-fg bg-accent/15' : 'hover:!text-fg'" @click="mood = m.id">
            {{ m.icon }} {{ m.label }}
          </button>
        </div>
      </div>

      <!-- controls -->
      <div class="flex-1 min-w-0 flex flex-col">
        <div class="flex items-center gap-1 px-5 pt-4">
          <button class="btn !py-1" :class="tab === 'look' ? '' : 'btn-ghost'" @click="tab = 'look'">🎨 Look</button>
          <button class="btn !py-1" :class="tab === 'brain' ? '' : 'btn-ghost'" @click="tab = 'brain'">🧠 Brain</button>
        </div>

        <div class="flex-1 overflow-y-auto px-5 py-4">
          <template v-if="tab === 'look'">
            <div class="label mb-2">Body</div>
            <div class="hscroll" @wheel="hwheel">
              <button v-for="b in BODY_PICKER" :key="b" class="opt" :class="{ on: look.body === b }" @click="pick('body', b)">
                <BotCharacter :look="{ ...look, body: b }" :color="p.color" :size="58" :still="look.body !== b" />
                <span>{{ LABEL[b] }}</span>
              </button>
            </div>
            <div class="label mt-5 mb-2">Eyes</div>
            <div class="hscroll" @wheel="hwheel">
              <button v-for="e in EYES" :key="e" class="opt" :class="{ on: look.eyes === e }" @click="pick('eyes', e)">
                <BotCharacter :look="{ ...look, eyes: e }" :color="p.color" :size="58" :still="look.eyes !== e" />
                <span>{{ LABEL[e] }}</span>
              </button>
            </div>
            <div class="label mt-5 mb-2">Accessory</div>
            <div class="hscroll" @wheel="hwheel">
              <button v-for="a in ACCESSORIES" :key="a" class="opt sm" :class="{ on: look.accessory === a }" @click="pick('accessory', a)">
                <BotCharacter :look="{ ...look, accessory: a }" :color="p.color" :size="46" :still="look.accessory !== a" />
                <span>{{ LABEL[a] }}</span>
              </button>
            </div>
            <div class="label mt-5 mb-2">Colour</div>
            <div class="flex items-center gap-2">
              <button v-for="c in BOT_COLORS" :key="c" class="w-8 h-8 rounded-full border-2 transition hover:scale-110"
                      :style="{ background: c, borderColor: p.color.toLowerCase() === c.toLowerCase() ? 'var(--hv-fg)' : 'transparent' }" @click="p.color = c; stage?.poke()" />
              <label class="w-8 h-8 rounded-full border border-dashed border-line-2 grid place-items-center cursor-pointer text-muted text-[13px] relative overflow-hidden" title="Custom colour">
                +<input v-model="p.color" type="color" class="absolute inset-0 opacity-0 cursor-pointer" />
              </label>
            </div>
            <div class="label mt-5 mb-2">Emoji tag <span class="normal-case tracking-normal font-normal">— shown next to its name in lists and notifications</span></div>
            <div class="flex flex-wrap gap-1.5">
              <button v-for="a in EMOJI" :key="a" class="w-8 h-8 rounded-lg border text-lg" :class="p.avatar === a ? 'border-accent bg-panel-2' : 'border-line'" @click="p.avatar = a">{{ a }}</button>
            </div>
          </template>

          <div v-else class="grid grid-cols-2 gap-4">
            <label class="space-y-1"><span class="label">Name</span><input v-model="p.name" class="input" placeholder="e.g. Pixel" />
              <span v-if="!isNew && p.name.trim() && p.name.trim() !== bot!.id" class="block text-[11px] text-muted">Display name only. Its folder stays <span class="font-mono">Bots/{{ bot!.id }}/</span>, so memory and sessions are untouched.</span>
            </label>
            <label class="space-y-1"><span class="label">Role</span><input v-model="p.role" class="input" placeholder="One line: what it does" /></label>
            <label class="space-y-1"><span class="label">Model</span>
              <select v-model="p.model" class="input"><option v-for="m in ['default', 'opus', 'sonnet', 'haiku', 'fable']" :key="m" :value="m">{{ m }}</option></select>
            </label>
            <label class="space-y-1"><span class="label">Effort</span>
              <select v-model="p.effort" class="input"><option v-for="m in ['default', 'low', 'medium', 'high', 'xhigh', 'max']" :key="m" :value="m">{{ m }}</option></select>
            </label>
            <label class="space-y-1"><span class="label">Permission mode</span>
              <select v-model="p.permission_mode" class="input"><option v-for="m in ['default', 'acceptEdits', 'plan', 'auto']" :key="m" :value="m">{{ m }}</option></select>
            </label>
            <div class="space-y-1">
              <span class="label">Abilities</span>
              <label class="flex items-center gap-2 text-[12.5px] py-1"><input v-model="p.chrome" type="checkbox" class="accent-[#c678dd]" /> 🌐 Chrome (launch with --chrome)</label>
              <label class="flex items-center gap-2 text-[12.5px]"><input v-model="p.orchestrator" type="checkbox" class="accent-[#c678dd]" /> 🧭 Orchestrator tools (hive MCP)</label>
            </div>
            <div class="space-y-1 col-span-2">
              <span class="label">Working folder</span>
              <div class="flex gap-2">
                <input v-model="p.cwd" class="input font-mono !text-[12px]" placeholder="Defaults to the bot's vault folder" />
                <button class="btn" @click="pickFolder">Choose…</button>
              </div>
              <div class="text-[11px] text-muted">Point coding bots at a repo to get live diffs. Identity & memory load from the vault either way.</div>
            </div>
            <label class="space-y-1 col-span-2"><span class="label">Description</span><textarea v-model="description" rows="2" class="input resize-none" /></label>
            <label v-if="isNew" class="space-y-1 col-span-2"><span class="label">Personality & rules (CLAUDE.md)</span><textarea v-model="claudeMd" rows="7" class="input font-mono !text-[12px] resize-y" /></label>
          </div>
        </div>

        <div class="flex items-center gap-2 px-5 py-3 border-t border-line">
          <button v-if="!isNew && !bot?.profile.orchestrator" class="btn btn-ghost btn-danger !px-2" :disabled="busy"
                  :title="`Stops ${p.name} and moves its folder (memory, reports) to Archive/Bots/`" @click="remove">
            🗑 {{ confirmDelete ? 'Click again to delete' : 'Delete bot' }}
          </button>
          <span v-if="err" class="text-bad text-[12px]">{{ err }}</span>
          <span v-else-if="confirmDelete" class="text-[11.5px] text-muted">Its memory and reports move to <span class="font-mono">Archive/Bots/</span>.</span>
          <span v-else class="text-[11.5px] text-muted">Saved as Markdown in <span class="font-mono">Bots/{{ isNew ? (p.name || '…') : bot!.id }}/Bot.md</span></span>
          <div class="flex-1" />
          <button class="btn btn-ghost" @click="emit('close')">Cancel</button>
          <button class="btn btn-primary" :disabled="busy" @click="save">{{ isNew ? '✨ Bring to life' : 'Save' }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.stage {
  background:
    radial-gradient(ellipse 70% 55% at 50% 42%, color-mix(in srgb, var(--c) 22%, transparent), transparent 70%),
    linear-gradient(180deg, var(--hv-bg-2), var(--hv-bg));
  transition: background .4s;
}
.floor {
  position: absolute; left: 0; right: 0; bottom: 0; height: 45%;
  background-image: linear-gradient(var(--hv-line) 1px, transparent 1px), linear-gradient(90deg, var(--hv-line) 1px, transparent 1px);
  background-size: 28px 28px;
  mask-image: linear-gradient(to bottom, transparent, #000 40%, transparent);
  -webkit-mask-image: linear-gradient(to bottom, transparent, #000 40%, transparent);
  transform: perspective(300px) rotateX(55deg); transform-origin: bottom; opacity: .55;
}
.opt {
  display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 10px 6px 8px;
  border-radius: 14px; border: 1px solid var(--hv-line); background: var(--hv-panel-2);
  font-size: 11px; color: var(--hv-fg-2); transition: border-color .15s, background .15s, transform .15s;
}
.opt:hover { transform: translateY(-2px); border-color: var(--hv-line-2); }
.hscroll {
  display: flex; gap: 8px; overflow-x: auto; scroll-snap-type: x proximity; scroll-padding: 0 12px;
  padding: 4px 2px 10px; margin: 0 -2px;
  mask-image: linear-gradient(90deg, transparent, #000 14px, #000 calc(100% - 28px), transparent);
  -webkit-mask-image: linear-gradient(90deg, transparent, #000 14px, #000 calc(100% - 28px), transparent);
  scrollbar-width: thin; scrollbar-color: var(--hv-line-2) transparent;
}
.hscroll .opt { flex: none; width: 92px; scroll-snap-align: start; }
.hscroll .opt.sm { width: 74px; padding: 8px 4px 6px; }
.name-edit {
  background: transparent; text-align: center; border-radius: 8px; padding: 1px 6px; color: var(--hv-fg);
  border: 1px dashed transparent; outline: none; transition: border-color .15s, background .15s;
}
.name-edit:hover { border-color: var(--hv-line-2); }
.name-edit:focus { border-color: var(--hv-accent); background: color-mix(in srgb, var(--hv-panel-2) 70%, transparent); }
.name-edit::placeholder { color: var(--hv-fg-2); }
.opt.on { border-color: var(--hv-accent); background: color-mix(in srgb, var(--hv-accent) 12%, var(--hv-panel-2)); color: var(--hv-fg); }
</style>
