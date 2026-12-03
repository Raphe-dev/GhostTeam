// Renders the GhostTeam app icon: a big gradient ghost with two smaller ghosts peeking out behind it,
// on a dark rounded tile (macOS icon grid: 824px tile inside a 1024px canvas).
// The ghost artwork matches the in-app logo (ui/src/components/GhostLogo.vue); keep them in sync.
//
// Usage: node scripts/make-icon.mjs [out.png] && npx tauri icon src-tauri/icons/source.png
// Needs Google Chrome installed (used headless to rasterise the SVG). Set CHROME=/path/to/chrome to override.
import { writeFileSync, mkdtempSync, existsSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const out = resolve(process.argv[2] ?? 'src-tauri/icons/source.png')

// One ghost in a 0..100 box (x 17..83, y 15..~90)
const GHOST = 'M17 48 A33 33 0 0 1 83 48 V85 Q77.5 94 71.5 86.5 Q66 79 60.5 86.5 Q55 94 50 86.5 Q45 79 39.5 86.5 Q34 94 28.5 86.5 Q23 79 17 85 Z'
const MAIN = 'translate(50 26) scale(.9) translate(-50 -15)'
const LEFT = 'translate(19 17) rotate(-10) scale(.47) translate(-50 -15)'
const RIGHT = 'translate(81 17) rotate(10) scale(.47) translate(-50 -15)'

const face = (smile = true) => `
    <ellipse cx="38" cy="48" rx="6.5" ry="8.5" fill="#15151f"/>
    <ellipse cx="62" cy="48" rx="6.5" ry="8.5" fill="#15151f"/>
    <circle cx="40" cy="45" r="2.2" fill="#fff" opacity=".92"/>
    <circle cx="64" cy="45" r="2.2" fill="#fff" opacity=".92"/>${smile ? `
    <path d="M44 62 Q50 67 56 62" fill="none" stroke="#15151f" stroke-width="3.5" stroke-linecap="round"/>` : ''}`

const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <defs>
    <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#22223a"/><stop offset="1" stop-color="#0c0c15"/>
    </linearGradient>
    <radialGradient id="glow" cx=".5" cy=".55" r=".5">
      <stop offset="0" stop-color="#6d6af0" stop-opacity=".38"/><stop offset="1" stop-color="#6d6af0" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset=".5" stop-color="#fff" stop-opacity=".03"/><stop offset="1" stop-color="#fff" stop-opacity=".06"/>
    </linearGradient>
    <linearGradient id="g-main" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#c678dd"/><stop offset=".55" stop-color="#61afef"/><stop offset="1" stop-color="#98c379"/>
    </linearGradient>
    <linearGradient id="g-left" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#d48ee8"/><stop offset="1" stop-color="#8a63d2"/>
    </linearGradient>
    <linearGradient id="g-right" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#b3dc8f"/><stop offset="1" stop-color="#4aa9b8"/>
    </linearGradient>
    <linearGradient id="sheen" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity="0"/>
    </linearGradient>
    <path id="ghost" d="${GHOST}"/>
    <clipPath id="main-clip"><use href="#ghost" transform="${MAIN}"/></clipPath>
    <mask id="cut" maskUnits="userSpaceOnUse" x="-20" y="-20" width="140" height="140">
      <rect x="-20" y="-20" width="140" height="140" fill="#fff"/>
      <use href="#ghost" transform="${MAIN}" fill="#000" stroke="#000" stroke-width="6" stroke-linejoin="round"/>
    </mask>
    <filter id="drop" x="-20%" y="-20%" width="140%" height="140%">
      <feDropShadow dx="0" dy="10" stdDeviation="14" flood-color="#000" flood-opacity=".45"/>
    </filter>
    <filter id="soft"><feGaussianBlur stdDeviation="2.2"/></filter>
  </defs>

  <g filter="url(#drop)">
    <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#tile)"/>
  </g>
  <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#glow)"/>
  <rect x="101.5" y="101.5" width="821" height="821" rx="183.5" fill="none" stroke="url(#rim)" stroke-width="3"/>

  <g transform="translate(512 520) scale(6.9) translate(-50 -53)">
    <ellipse cx="50" cy="98" rx="27" ry="3.2" fill="#000" opacity=".35" filter="url(#soft)"/>
    <g mask="url(#cut)" opacity=".92">
      <g transform="${LEFT}"><use href="#ghost" fill="url(#g-left)"/>${face(false)}</g>
      <g transform="${RIGHT}"><use href="#ghost" fill="url(#g-right)"/>${face(false)}</g>
    </g>
    <g transform="${MAIN}">
      <use href="#ghost" fill="url(#g-main)"/>
      <ellipse cx="38" cy="28" rx="16" ry="9" fill="url(#sheen)" transform="rotate(-25 38 28)" clip-path="url(#main-clip)" opacity=".7"/>
      ${face(true)}
    </g>
  </g>
</svg>`

const chrome = process.env.CHROME ?? [
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser',
].find(existsSync)
if (!chrome) throw new Error('Google Chrome not found; set CHROME=/path/to/chrome')

const dir = mkdtempSync(join(tmpdir(), 'ghostteam-icon-'))
writeFileSync(join(dir, 'icon.svg'), svg)
writeFileSync(join(dir, 'icon.html'), `<!doctype html><style>html,body{margin:0;background:transparent}svg{display:block}</style>${svg}`)
execFileSync(chrome, [
  '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1',
  '--default-background-color=00000000', '--window-size=1024,1024',
  `--screenshot=${out}`, `file://${join(dir, 'icon.html')}`,
], { stdio: 'ignore' })
console.log(`wrote ${out} (svg: ${join(dir, 'icon.svg')})`)
