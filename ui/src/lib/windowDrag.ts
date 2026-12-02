// Title-bar behaviour for GhostTeam's own (overlay) title areas, marked with class="drag":
// drag to move the window, double-click to maximise / restore, like a regular window.
// (The webview ignores CSS app-region, so this is done in code.)
import { getCurrentWindow } from '@tauri-apps/api/window'

const INTERACTIVE = 'button, a, input, textarea, select, label, summary, [role="button"], [contenteditable], .no-drag'

export function installWindowDrag() {
  if (!(window as any).__TAURI_INTERNALS__ || (window as any).__HIVE_MOCK__) return
  const win = getCurrentWindow()
  window.addEventListener('mousedown', e => {
    if (e.button !== 0) return
    const t = e.target as HTMLElement | null
    if (!t?.closest('.drag') || t.closest(INTERACTIVE)) return
    e.preventDefault()
    if (e.detail === 2) win.toggleMaximize().catch(() => {})
    else if (e.detail === 1) win.startDragging().catch(() => {})
  })
}
