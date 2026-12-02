// Takes the README screenshots from the browser preview (demo data, no real account).
// 1. npm run dev   2. node scripts/screenshots.mjs   → docs/screenshots/*.png
// Only some: ONLY=diff-panel,bot-workspace node scripts/screenshots.mjs
// Uses your installed Chrome in headless mode through the DevTools protocol; no extra dependencies.
import { spawn } from 'node:child_process'
import { mkdirSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const URL = process.env.GT_URL ?? 'http://localhost:1420'
const OUT = 'docs/screenshots'
const CHROME = process.env.CHROME ?? {
  darwin: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  win32: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
}[process.platform] ?? 'google-chrome'
const W = 1440, H = 900

// localStorage set before each shot (prefixed keys are the app's own UI preferences)
const BASE = { 'hive.panelOpen': '0', 'hive.teamsCollapsed': '[]', 'hive.roomTeam': '' }
const SHOTS = [
  { name: 'mission-control', hash: '/', ls: {} },
  { name: 'bot-workspace', hash: '/bot/Coder', ls: { 'hive.panelOpen': '1', 'hive.panelW': '700', 'hive.diffLayout': 'side', 'hive.diffMode': 'code', 'hive.diffListW': '210', 'hive.diffCommitShut': '1' } },
  { name: 'team-room', hash: '/team', ls: { 'hive.roomTeam': 'PixelForge' } },
  { name: 'session-history', hash: '/manager', ls: {} },
  // just the side panel: changed files on the left, the whole file in Code mode on the right
  { name: 'diff-panel', hash: '/bot/Coder', ls: { 'hive.panelOpen': '1', 'hive.panelW': '900', 'hive.diffLayout': 'side', 'hive.diffMode': 'code', 'hive.diffListW': '260', 'hive.diffCommitShut': '1' }, clip: { selector: 'aside[data-zoom-zone="panel"]', maxH: 660 } },
  { name: 'bot-editor', hash: '/', ls: {}, run: `document.querySelector('[title="New bot"]').click()` },
]

const profile = mkdtempSync(join(tmpdir(), 'gt-shots-'))
const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=9333', `--user-data-dir=${profile}`, '--hide-scrollbars', '--force-dark-mode', 'about:blank'], { stdio: 'ignore' })
const sleep = ms => new Promise(r => setTimeout(r, ms))

async function cdp() {
  for (let i = 0; i < 50; i++) {
    try {
      const tabs = await (await fetch('http://127.0.0.1:9333/json')).json()
      const page = tabs.find(t => t.type === 'page')
      if (page) return page.webSocketDebuggerUrl
    } catch {}
    await sleep(200)
  }
  throw new Error('Chrome did not start')
}

const ws = new WebSocket(await cdp())
await new Promise(r => ws.addEventListener('open', r, { once: true }))
let id = 0
const pending = new Map()
ws.addEventListener('message', e => { const m = JSON.parse(e.data); pending.get(m.id)?.(m); pending.delete(m.id) })
const send = (method, params = {}) => new Promise((res, rej) => {
  const i = ++id
  pending.set(i, m => (m.error ? rej(new Error(`${method}: ${m.error.message}`)) : res(m.result)))
  ws.send(JSON.stringify({ id: i, method, params }))
})
const js = expr => send('Runtime.evaluate', { expression: expr, awaitPromise: true })

await send('Page.enable')
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 2, mobile: false })
await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] })
mkdirSync(OUT, { recursive: true })

const ONLY = process.env.ONLY?.split(',')
for (const s of SHOTS.filter(s => !ONLY || ONLY.includes(s.name))) {
  await send('Page.navigate', { url: `${URL}/#/` })
  await sleep(800)
  const ls = { ...BASE, ...s.ls }
  await js(`localStorage.clear(); ${Object.entries(ls).map(([k, v]) => `localStorage.setItem(${JSON.stringify(k)}, ${JSON.stringify(v)})`).join(';')}`)
  await send('Page.navigate', { url: `${URL}/#${s.hash}` })
  await sleep(500)
  await js('location.reload()')
  await sleep(2600)
  if (s.run) { await js(s.run); await sleep(900) }
  // freeze the cursor-following eyes and animations at a calm frame
  await js(`document.querySelectorAll('*').forEach(el => { el.getAnimations?.().forEach(a => { try { a.pause() } catch {} }) })`)
  let clip
  if (s.clip) {
    const r = (await js(`JSON.stringify(document.querySelector(${JSON.stringify(s.clip.selector)}).getBoundingClientRect())`)).result.value
    const b = JSON.parse(r)
    clip = { x: b.x, y: b.y, width: b.width, height: Math.min(b.height, s.clip.maxH ?? b.height), scale: 1 }
  }
  const { data } = await send('Page.captureScreenshot', { format: 'png', ...(clip && { clip }) })
  writeFileSync(join(OUT, `${s.name}.png`), Buffer.from(data, 'base64'))
  console.log('✓', s.name)
}

ws.close()
chrome.kill()
await sleep(300)
rmSync(profile, { recursive: true, force: true })
