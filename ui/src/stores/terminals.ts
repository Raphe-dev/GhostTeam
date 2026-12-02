// One xterm.js instance per PTY session, kept alive across view switches.
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { WebglAddon } from '@xterm/addon-webgl'
import { WebLinksAddon } from '@xterm/addon-web-links'
import { openUrl } from '@tauri-apps/plugin-opener'
import { api } from '@/lib/api'
import { readLive, type Live } from '@/lib/live'

interface Entry { term: Terminal; fit: FitAddon; ready: boolean; pending: string[]; opened: boolean }
const terms = new Map<string, Entry>()
const BASE_FONT = 12.5
let fontScale = 1
/** Console text size (Ctrl/⌘ + / −). */
export function setTerminalFontScale(s: number) {
  fontScale = s
  for (const [id, e] of terms) { e.term.options.fontSize = Math.round(BASE_FONT * s * 2) / 2; fitTerminal(id) }
}

function theme() {
  const dark = document.documentElement.classList.contains('dark')
  return dark
    ? { // One Dark
        background: '#282c34', foreground: '#abb2bf', cursor: '#528bff', cursorAccent: '#282c34', selectionBackground: '#3e4451',
        black: '#3f4451', red: '#e06c75', green: '#98c379', yellow: '#e5c07b', blue: '#61afef', magenta: '#c678dd', cyan: '#56b6c2', white: '#d7dae0',
        brightBlack: '#5c6370', brightRed: '#ef7c86', brightGreen: '#a9d18e', brightYellow: '#f0d197', brightBlue: '#7cc0f5', brightMagenta: '#d7a0e6', brightCyan: '#6fcbd6', brightWhite: '#ffffff' }
    : { // One Light
        background: '#ffffff', foreground: '#383a42', cursor: '#526fff', cursorAccent: '#ffffff', selectionBackground: '#e5e5e6',
        black: '#383a42', red: '#e45649', green: '#50a14f', yellow: '#c18401', blue: '#4078f2', magenta: '#a626a4', cyan: '#0184bc', white: '#a0a1a7',
        brightBlack: '#696c77', brightRed: '#e45649', brightGreen: '#50a14f', brightYellow: '#c18401', brightBlue: '#4078f2', brightMagenta: '#a626a4', brightCyan: '#0184bc', brightWhite: '#fafafa' }
}

export function ensureTerminal(id: string, withSnapshot = false): Entry {
  let e = terms.get(id)
  if (e) return e
  const term = new Terminal({
    cols: 120, rows: 40, // the PTY's size until the terminal is shown and fitted
    fontFamily: 'JetBrains Mono, SF Mono, Menlo, monospace',
    fontSize: Math.round(BASE_FONT * fontScale * 2) / 2,
    lineHeight: 1.18,
    cursorBlink: true,
    allowProposedApi: true,
    scrollback: 20000,
    macOptionIsMeta: true,
    theme: theme(),
  })
  const fit = new FitAddon()
  term.loadAddon(fit)
  term.loadAddon(new WebLinksAddon((_e, uri) => openUrl(uri)))
  term.onData(d => api.writePty(id, d).catch(() => {}))
  term.onResize(({ cols, rows }) => api.resizePty(id, cols, rows).catch(() => {}))
  e = { term, fit, ready: !withSnapshot, pending: [], opened: false }
  terms.set(id, e)
  if (withSnapshot) {
    const entry = e
    api.ptySnapshot(id).then(s => term.write(s)).catch(() => {}).finally(() => {
      entry.ready = true
      for (const p of entry.pending) term.write(p)
      entry.pending = []
    })
  }
  return e
}

export function writeTerminal(id: string, data: string) {
  const e = ensureTerminal(id)
  if (!e.ready) e.pending.push(data)
  else e.term.write(data)
}

const homes = new Map<string, HTMLElement>()
/** Puts the terminal back in its side-panel home after an inline (in-chat) view closes. */
export function returnTerminal(id: string) {
  const h = homes.get(id)
  if (h && h.isConnected) attachTerminal(id, h, true)
}

/** Moves the session's terminal into `host` (creating it on first use). */
export function attachTerminal(id: string, host: HTMLElement, home = true) {
  if (home) homes.set(id, host)
  const e = ensureTerminal(id)
  if (!e.opened) {
    e.term.open(host)
    try { e.term.loadAddon(new WebglAddon()) } catch { /* canvas fallback */ }
    e.opened = true
  } else if (e.term.element && e.term.element.parentElement !== host) {
    host.appendChild(e.term.element)
  }
  requestAnimationFrame(() => fitTerminal(id))
  return e
}

export function fitTerminal(id: string) {
  const e = terms.get(id)
  if (!e?.opened || !e.term.element?.offsetParent) return
  try { e.fit.fit() } catch { /* hidden */ }
}

export function focusTerminal(id: string) { terms.get(id)?.term.focus() }

export function retheme() { for (const e of terms.values()) e.term.options.theme = theme() }

export function hasTerminal(id: string) { return terms.has(id) }

export function fitAllTerminals() { for (const id of terms.keys()) fitTerminal(id) }

/** What Claude Code is drawing right now: the reply being written and its activity line. */
export function liveOf(id: string): Live | null {
  const e = terms.get(id)
  return e ? readLive(e.term.buffer.active, e.term.cols) : null
}
