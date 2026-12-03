<script setup lang="ts">
import MiniTip from './MiniTip.vue'
import { hideTip } from '@/lib/tip'
import { computed, nextTick, reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useHive } from '@/stores/hive'
import type { Bot, Team } from '@/lib/api'
import GhostLogo from './GhostLogo.vue'
import Icon from './Icon.vue'
import BotAvatar from './BotAvatar.vue'
import BotEditor from './BotEditor.vue'
import SidebarBot from './SidebarBot.vue'

const hive = useHive()
const route = useRoute()
const creating = ref(false)
import { watch } from 'vue'
watch(() => route.fullPath, () => (creating.value = false))
const nav = computed(() => [
  { to: '/', name: 'home', label: 'Mission Control', icon: 'home', badge: hive.needsYou.length },
  { to: '/team', name: 'team', label: 'Team Room', icon: 'team', badge: hive.pendingApprovals.length, amber: true },
  { to: '/vault', name: 'vault', label: 'Vault', icon: 'vault' },
  { to: '/schedules', name: 'schedules', label: 'Schedules', icon: 'clock' },
  { to: '/manager', name: 'manager', label: 'Claude Code Manager', icon: 'chart' },
])
const isMac = computed(() => hive.platform === 'macos')
// icons-only sidebar, toggled by the caret on its border (remembered)
const mini = ref(localStorage.getItem('hive.sidebarMini') === '1')
watch(mini, v => { localStorage.setItem('hive.sidebarMini', v ? '1' : '0'); hideTip() })
const router = useRouter()

// ── teams ──
const teamIds = computed(() => new Set(hive.teams.map(t => t.id)))
const loose = computed(() => hive.bots.filter(b => !b.profile.team || !teamIds.value.has(b.profile.team)))
const membersOf = (t: Team) => hive.bots.filter(b => b.profile.team === t.id)
const collapsed = reactive(new Set<string>(JSON.parse(localStorage.getItem('hive.teamsCollapsed') ?? '[]')))
function toggle(id: string) {
  collapsed.has(id) ? collapsed.delete(id) : collapsed.add(id)
  localStorage.setItem('hive.teamsCollapsed', JSON.stringify([...collapsed]))
}
// what a collapsed team hides: someone waiting on you, someone working, unread replies
function summary(t: Team) {
  const m = membersOf(t)
  return {
    needs: m.some(b => hive.statusOf(b.id) === 'needs_you'),
    working: m.some(b => hive.statusOf(b.id) === 'working'),
    unread: m.reduce((n, b) => n + (hive.unread[b.id]?.n ?? 0), 0),
  }
}

const err = ref('')
const flash = (m: string) => { err.value = m; setTimeout(() => (err.value = ''), 4000) }
// new team
const naming = ref(false)
const newName = ref('')
const nameInput = ref<HTMLInputElement>()
async function startNaming() { mini.value = false; naming.value = true; newName.value = ''; await nextTick(); nameInput.value?.focus() }
watch(() => hive.newBotTick, () => (creating.value = true))
watch(() => hive.newTeamTick, startNaming)
async function addTeam() {
  if (!naming.value) return
  const n = newName.value.trim()
  naming.value = false
  if (!n) return
  try { await hive.createTeam(n) } catch (e) { flash(String(e)) }
}
// team menu: rename, memory, delete
const menuFor = ref<string | null>(null)
const confirmDelete = ref(false)
const renaming = ref<string | null>(null)
const renameText = ref('')
const renameInput = ref<HTMLInputElement[]>()
function openMenu(t: Team) { menuFor.value = menuFor.value === t.id ? null : t.id; confirmDelete.value = false }
async function startRename(t: Team) { menuFor.value = null; renaming.value = t.id; renameText.value = t.name; await nextTick(); renameInput.value?.[0]?.select() }
async function doRename(t: Team) {
  if (renaming.value !== t.id) return
  const n = renameText.value.trim()
  renaming.value = null
  if (n && n !== t.name) try { await hive.renameTeam(t.id, n) } catch (e) { flash(String(e)) }
}
function openMemory(t: Team) { menuFor.value = null; router.push({ name: 'vault', query: { file: `Teams/${t.id}/MEMORY.md` } }) }
async function removeTeam(t: Team) {
  if (!confirmDelete.value) { confirmDelete.value = true; return }
  menuFor.value = null
  try { await hive.deleteTeam(t.id) } catch (e) { flash(String(e)) }
}

// ── drag a bot onto a team (pointer-based, so it works the same in every webview) ──
const drag = reactive({ bot: null as Bot | null, active: false, x: 0, y: 0, sx: 0, sy: 0, over: undefined as string | undefined })
let justDragged = false
function down(e: PointerEvent, b: Bot) {
  if (e.button !== 0) return
  Object.assign(drag, { bot: b, active: false, sx: e.clientX, sy: e.clientY, over: undefined })
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up, { once: true })
}
function move(e: PointerEvent) {
  if (!drag.active && Math.hypot(e.clientX - drag.sx, e.clientY - drag.sy) < 6) return
  if (!drag.active) { drag.active = true; document.body.classList.add('hv-grabbing'); menuFor.value = null }
  drag.x = e.clientX; drag.y = e.clientY
  const el = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-drop]') as HTMLElement | null
  drag.over = el?.dataset.drop
}
async function up() {
  window.removeEventListener('pointermove', move)
  document.body.classList.remove('hv-grabbing')
  const { bot, active, over } = drag
  Object.assign(drag, { bot: null, active: false, over: undefined })
  if (!active || !bot) return
  justDragged = true
  setTimeout(() => (justDragged = false), 0)
  if (over === undefined) return
  const team = over === '-' ? null : over
  const current = bot.profile.team && teamIds.value.has(bot.profile.team) ? bot.profile.team : null
  if (team === current) return
  if (team && collapsed.has(team)) toggle(team)
  try { await hive.setBotTeam(bot.id, team) } catch (e) { flash(String(e)) }
}
// a drag ends with a click on the link: don't navigate
function swallow(e: MouseEvent) { if (justDragged) { e.preventDefault(); e.stopPropagation() } }
</script>

<template>
  <aside class="sidebar relative shrink-0 h-full flex flex-col border-r border-line bg-bg-2/80" :class="mini ? 'w-[76px]' : 'w-[248px]'">
    <MiniTip />
    <!-- hover the border: a caret in the middle collapses / expands the sidebar -->
    <div class="edge">
      <button class="caret no-drag" :title="mini ? 'Expand sidebar' : 'Collapse sidebar'" @click="mini = !mini">
        <svg width="10" height="10" viewBox="0 0 10 10" :style="{ transform: mini ? 'rotate(180deg)' : '' }"><path d="M6.5 2 3.5 5l3 3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </div>

    <div class="drag h-[52px] shrink-0 flex items-center gap-2" :class="mini ? '' : isMac ? 'pl-[84px]' : 'pl-4'">
      <template v-if="!mini">
        <GhostLogo :size="22" :active="hive.anyWorking" class="no-drag" />
        <span class="font-semibold tracking-tight text-[14px]">GhostTeam</span>
      </template>
      <GhostLogo v-else-if="!isMac" :size="22" :active="hive.anyWorking" class="no-drag mx-auto" />
    </div>
    <div :class="mini ? 'px-[14px]' : 'px-3'">
      <button class="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg border border-line bg-panel text-muted text-[12.5px] hover:border-line-2"
              :class="mini ? 'justify-center !px-0' : ''" :title="mini ? 'Search (⌘K)' : undefined" @click="hive.paletteOpen = true">
        <Icon name="search" :size="14" /><template v-if="!mini"> Search…<span class="ml-auto kbd">⌘K</span></template>
      </button>
    </div>
    <nav class="pt-3 space-y-0.5" :class="mini ? 'px-[14px]' : 'px-3'">
      <RouterLink v-for="n in nav" :key="n.to" :to="n.to" :title="mini ? n.label : undefined"
        class="relative flex items-center gap-2.5 py-[7px] rounded-lg text-[13px] transition-colors"
        :class="[route.name === n.name ? 'bg-panel text-fg shadow-sm border border-line' : 'text-fg-2 hover:bg-panel/60 border border-transparent', mini ? 'justify-center' : 'px-2.5']">
        <Icon :name="n.icon" :size="16" />
        <span v-if="!mini" class="flex-1">{{ n.label }}</span>
        <span v-if="n.badge" class="min-w-[18px] h-[18px] px-1 grid place-items-center rounded-full text-[10.5px] font-semibold text-white"
              :class="[n.amber ? 'bg-warn animate-pulse' : 'bg-accent', mini ? 'absolute -top-1 -right-1 scale-90' : '']">{{ n.badge }}</span>
      </RouterLink>
    </nav>

    <div v-if="!mini" class="flex items-center px-5 pt-5 pb-1.5">
      <span class="label">Bots</span>
      <button class="ml-auto text-muted hover:text-fg" title="New team" @click="startNaming"><Icon name="team" :size="15" /></button>
      <button class="ml-2 text-muted hover:text-fg" title="New bot" @click="creating = true"><Icon name="plus" :size="15" /></button>
    </div>
    <div v-else class="flex justify-center gap-3 pt-5 pb-1.5 mx-[14px] border-t border-line mt-3">
      <button class="text-muted hover:text-fg" title="New team" @click="startNaming"><Icon name="team" :size="15" /></button>
      <button class="text-muted hover:text-fg" title="New bot" @click="creating = true"><Icon name="plus" :size="15" /></button>
    </div>
    <div class="flex-1 overflow-y-auto pb-3" :class="mini ? 'px-[10px]' : 'px-3'" @click.capture="swallow" @scroll.passive="hideTip">
      <div v-if="err" class="mx-2 mb-2 text-[11.5px] text-bad">{{ err }}</div>

      <!-- bots without a team -->
      <div data-drop="-" class="space-y-0.5 rounded-xl transition-colors" :class="drag.active && drag.over === '-' ? 'drop-on' : ''">
        <SidebarBot v-for="b in loose" :key="b.id" :b="b" :mini="mini" :dragging="drag.active && drag.bot?.id === b.id" @pointerdown="(e: PointerEvent) => down(e, b)" />
        <div v-if="drag.active && !loose.length" class="drop-hint">Drop here to take it out of its team</div>
      </div>
      <div v-if="!hive.bots.length" class="px-2 py-3 text-[12px] text-muted">No bots yet.</div>

      <!-- teams -->
      <div v-for="t in hive.teams" :key="t.id" :data-drop="t.id" class="mt-2 rounded-xl transition-colors" :class="drag.active && drag.over === t.id ? 'drop-on' : ''">
        <div v-if="mini" class="mx-2 my-1.5 h-px bg-line" :title="t.name" />
        <div v-else class="team-head group">
          <input v-if="renaming === t.id" ref="renameInput" v-model="renameText" class="rename" @keydown.enter.prevent="doRename(t)" @keydown.esc="renaming = null" @blur="doRename(t)" />
          <button v-else class="flex-1 min-w-0 flex items-center gap-1.5 text-left" :title="collapsed.has(t.id) ? 'Expand' : 'Collapse'" @click="toggle(t.id)">
            <svg class="chev shrink-0" :class="{ shut: collapsed.has(t.id) }" width="10" height="10" viewBox="0 0 10 10"><path d="M2.5 3.5 5 6l2.5-2.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
            <span class="truncate">{{ t.name }}</span>
            <template v-if="collapsed.has(t.id)">
              <span v-if="summary(t).needs" class="dot bg-warn animate-pulse" title="Someone on this team needs you" />
              <span v-else-if="summary(t).working" class="dot bg-accent animate-pulse" title="Working" />
            </template>
          </button>
          <span v-if="collapsed.has(t.id) && summary(t).unread" class="count-unread">{{ summary(t).unread }}</span>
          <span class="text-[10.5px] text-muted tabular-nums">{{ membersOf(t).length }}</span>
          <button class="more" title="Team options" @click="openMenu(t)">⋯</button>
          <div v-if="menuFor === t.id" class="menu card glass" @click.stop>
            <button @click="startRename(t)">Rename</button>
            <button @click="openMemory(t)">Team memory</button>
            <button class="!text-bad" @click="removeTeam(t)">{{ confirmDelete ? 'Click again to delete' : 'Delete team' }}</button>
            <div v-if="confirmDelete" class="px-2.5 pb-1.5 text-[10.5px] text-muted leading-snug">Its bots move out of the team. Its memory stays in Teams/{{ t.id }}.</div>
          </div>
        </div>
        <div v-show="mini || !collapsed.has(t.id)" class="space-y-0.5">
          <SidebarBot v-for="b in membersOf(t)" :key="b.id" :b="b" :mini="mini" :dragging="drag.active && drag.bot?.id === b.id" @pointerdown="(e: PointerEvent) => down(e, b)" />
          <div v-if="!membersOf(t).length && !mini" class="drop-hint">Drag bots here</div>
        </div>
      </div>

      <div v-if="naming" class="mt-2 px-2">
        <input ref="nameInput" v-model="newName" class="input !py-1 text-[12.5px]" placeholder="Team name, then Enter" @keydown.enter="addTeam" @keydown.esc="naming = false" @blur="addTeam" />
      </div>
    </div>

    <!-- what's being dragged -->
    <div v-if="drag.active && drag.bot" class="ghost" :style="{ left: drag.x + 12 + 'px', top: drag.y - 18 + 'px' }">
      <BotAvatar :bot="drag.bot.id" :size="30" :halo="false" />
      <span class="text-[12.5px] font-medium">{{ drag.bot.profile.name }}</span>
    </div>
    <div v-if="menuFor" class="fixed inset-0 z-30" @click="menuFor = null" />

    <div class="border-t border-line p-3 flex items-center gap-1" :class="mini ? 'flex-col' : ''">
      <RouterLink to="/settings" class="btn btn-ghost !px-2" :title="mini ? 'Settings' : undefined"><Icon name="gear" :size="15" /><template v-if="!mini"> Settings</template></RouterLink>
      <div v-if="!mini" class="flex-1" />
      <button class="btn btn-ghost !px-2" :title="hive.theme === 'dark' ? 'Light theme' : 'Dark theme'" @click="hive.toggleTheme()">
        <Icon :name="hive.theme === 'dark' ? 'sun' : 'moon'" :size="15" />
      </button>
    </div>
    <BotEditor v-if="creating" @close="creating = false" @saved="b => $router.push(`/bot/${encodeURIComponent(b.id)}`)" />
  </aside>
</template>

<style scoped>
.sidebar { transition: width .18s ease; }
/* a thin strip over the right border; hovering it shows the caret halfway down */
.edge { position: absolute; top: 52px; bottom: 0; right: -6px; width: 12px; z-index: 25; }
.caret { position: absolute; top: 50%; left: 50%; transform: translate(-50%, -50%) scale(.85); width: 20px; height: 20px; border-radius: 99px;
  display: grid; place-items: center; color: var(--hv-muted); background: var(--hv-panel); border: 1px solid var(--hv-line-2, var(--hv-line));
  box-shadow: 0 2px 8px rgb(0 0 0 / .25); opacity: 0; transition: opacity .15s, transform .15s, color .15s; }
.edge:hover .caret { opacity: 1; transform: translate(-50%, -50%) scale(1); }
.caret:hover { color: var(--hv-fg); }
.team-head { position: relative; display: flex; align-items: center; gap: 6px; padding: 6px 8px 4px; font-size: 11px; font-weight: 600;
  letter-spacing: .04em; text-transform: uppercase; color: var(--hv-muted); }
.team-head:hover { color: var(--hv-fg-2); }
.chev { transition: transform .15s; }
.chev.shut { transform: rotate(-90deg); }
.dot { width: 6px; height: 6px; border-radius: 99px; flex: none; }
.count-unread { min-width: 16px; height: 16px; padding: 0 4px; border-radius: 8px; display: grid; place-items: center; font-size: 10px; font-weight: 700;
  color: #fff; background: var(--hv-accent); letter-spacing: 0; }
.more { opacity: 0; padding: 0 4px; border-radius: 6px; font-size: 14px; line-height: 1; letter-spacing: 0; color: var(--hv-muted); }
.team-head:hover .more, .more:focus-visible { opacity: 1; }
.more:hover { color: var(--hv-fg); background: var(--hv-panel); }
.rename { min-width: 0; flex: 1; background: var(--hv-panel); border: 1px solid var(--hv-line-2); border-radius: 6px; padding: 1px 6px;
  font-size: 12px; font-weight: 500; text-transform: none; letter-spacing: 0; color: var(--hv-fg); outline: none; }
.menu { position: absolute; right: 4px; top: 26px; z-index: 40; min-width: 170px; padding: 4px; text-transform: none; letter-spacing: 0; font-weight: 400; }
.menu button { display: block; width: 100%; text-align: left; padding: 6px 10px; border-radius: 6px; font-size: 12.5px; color: var(--hv-fg); }
.menu button:hover { background: var(--hv-panel-2); }
.drop-hint { margin: 2px 4px; padding: 10px; border: 1px dashed var(--hv-line-2); border-radius: 10px; text-align: center; font-size: 11.5px; color: var(--hv-muted); }
.drop-on { background: color-mix(in srgb, var(--hv-accent) 10%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--hv-accent) 45%, transparent); }
.ghost { position: fixed; z-index: 60; pointer-events: none; display: flex; align-items: center; gap: 8px; padding: 4px 12px 4px 6px; border-radius: 12px;
  background: var(--hv-panel); border: 1px solid var(--hv-line-2); box-shadow: 0 10px 30px rgba(0,0,0,.35); }
</style>
<style>
.hv-grabbing, .hv-grabbing * { cursor: grabbing !important; user-select: none !important; }
</style>
