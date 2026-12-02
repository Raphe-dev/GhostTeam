// Ctrl/⌘ +, Ctrl/⌘ −, Ctrl/⌘ 0: text size of the section you're working in — the chat, or the
// right-hand panel (console, diff, memory…). Each remembers its own size across launches.
import { setTerminalFontScale } from '@/stores/terminals'

type Zone = 'chat' | 'panel'
const STEPS = [0.8, 0.9, 1, 1.1, 1.2, 1.35, 1.5, 1.7]
const VAR: Record<Zone, string> = { chat: '--hv-text-scale', panel: '--hv-panel-scale' }
const LABEL: Record<Zone, string> = { chat: 'Chat text', panel: 'Panel text' }
const scale: Record<Zone, number> = {
  chat: Number(localStorage.getItem('hive.textScale')) || 1,
  panel: Number(localStorage.getItem('hive.panelScale')) || 1,
}
let lastZone: Zone = 'chat'

function apply(zone: Zone, z: number, announce = true) {
  scale[zone] = z
  localStorage.setItem(zone === 'chat' ? 'hive.textScale' : 'hive.panelScale', String(z))
  document.documentElement.style.setProperty(VAR[zone], String(z))
  if (zone === 'panel') setTerminalFontScale(z)
  if (announce) toast(`${LABEL[zone]} ${Math.round(z * 100)}%`)
}

function step(zone: Zone, dir: 1 | -1) {
  const i = STEPS.findIndex(s => s >= scale[zone] - 0.001)
  const cur = i < 0 ? STEPS.length - 1 : i
  apply(zone, STEPS[Math.max(0, Math.min(STEPS.length - 1, cur + dir))])
}

/** The section you last clicked or typed in (falls back to the chat). */
function zoneOf(el: Element | null): Zone | null {
  const z = el?.closest?.('[data-zoom-zone]')?.getAttribute('data-zoom-zone')
  return z === 'chat' || z === 'panel' ? z : null
}
function currentZone(): Zone {
  const z = zoneOf(document.activeElement) ?? lastZone
  // the panel may have been closed since
  return z === 'panel' && !document.querySelector('[data-zoom-zone="panel"]') ? 'chat' : z
}

let el: HTMLDivElement | null = null, t = 0
function toast(text: string) {
  if (!el) {
    el = document.createElement('div')
    el.style.cssText = 'position:fixed;top:14px;left:50%;transform:translateX(-50%);z-index:9999;padding:4px 12px;border-radius:999px;font:600 12px ui-sans-serif,system-ui;background:var(--hv-panel-2);color:var(--hv-fg);border:1px solid var(--hv-line-2);box-shadow:0 8px 24px -8px #0008;transition:opacity .25s;pointer-events:none'
    document.body.appendChild(el)
  }
  el.textContent = text
  el.style.opacity = '1'
  clearTimeout(t)
  t = window.setTimeout(() => el && (el.style.opacity = '0'), 900)
}

export function installZoom() {
  apply('chat', scale.chat, false)
  apply('panel', scale.panel, false)
  const track = (e: Event) => { const z = zoneOf(e.target as Element); if (z) lastZone = z }
  window.addEventListener('pointerdown', track, { capture: true })
  window.addEventListener('focusin', track, { capture: true })
  window.addEventListener('keydown', e => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return
    const dir = e.key === '=' || e.key === '+' ? 1 : e.key === '-' || e.key === '_' ? -1 : e.key === '0' ? 0 : null
    if (dir === null) return
    // swallow it so the console doesn't also receive a control character
    e.preventDefault(); e.stopPropagation()
    const zone = currentZone()
    if (dir === 0) apply(zone, 1)
    else step(zone, dir)
  }, { capture: true })
}
