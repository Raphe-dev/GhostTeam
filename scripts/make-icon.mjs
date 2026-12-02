// Renders the GhostTeam app icon (a gradient ghost on a dark rounded square) to a 1024px PNG, no dependencies.
// Usage: node scripts/make-icon.mjs src-tauri/icons/source.png && npx tauri icon src-tauri/icons/source.png
import { deflateSync } from 'node:zlib'
import { writeFileSync } from 'node:fs'
const S = 1024, px = Buffer.alloc(S * S * 4)
const lerp = (a, b, t) => a + (b - a) * t
const stops = [[198, 120, 221], [97, 175, 239], [152, 195, 121]]
const grad = t => { t = Math.min(1, Math.max(0, t)); const i = t < 0.55 ? 0 : 1, f = i ? (t - 0.55) / 0.45 : t / 0.55; return stops[i].map((c, k) => lerp(c, stops[i + 1][k], f)) }
// all shapes in a 0..100 box, like the in-app logo (GhostLogo.vue)
const ghost = (x, y) => {
  if (x < 17 || x > 83 || y < 15) return false
  if (y < 48) return Math.hypot(x - 50, y - 48) <= 33
  // wavy hem: five scallops between x=17 and x=83
  const hem = 85.5 + 5 * Math.cos(((x - 17) / 11) * Math.PI)
  return y <= hem
}
const ellipse = (x, y, cx, cy, rx, ry) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1
// smile: an arc from 50° to 130° below its centre, with round ends
const SA = [50, 130].map(d => [50 + 12.5 * Math.cos(d * Math.PI / 180), 52 + 12.5 * Math.sin(d * Math.PI / 180)])
const smile = (x, y) => {
  const a = Math.atan2(y - 52, x - 50) * 180 / Math.PI
  if (a >= 50 && a <= 130 && Math.abs(Math.hypot(x - 50, y - 52) - 12.5) < 1.9) return true
  return SA.some(([px, py]) => Math.hypot(x - px, y - py) < 1.9)
}
const SS = 3 // supersampling for smooth edges
for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
  const i = (y * S + x) * 4, cx = S / 2, cy = S / 2
  const rx = Math.max(Math.abs(x - cx) - 380, 0), ry = Math.max(Math.abs(y - cy) - 380, 0)
  if (Math.hypot(rx, ry) > 112) continue
  let acc = [0, 0, 0]
  for (let sy = 0; sy < SS; sy++) for (let sx = 0; sx < SS; sx++) {
    // map the icon so the ghost fills ~70% of it, a touch above centre
    const u = ((x + (sx + 0.5) / SS) / S) * 100, v = ((y + (sy + 0.5) / SS) / S) * 100
    const gx = (u - 50) / 0.72 + 50, gy = (v - 52) / 0.72 + 52
    let c = [16, 16, 26]
    const glow = Math.max(0, 1 - Math.hypot(gx - 50, gy - 55) / 60)
    c = c.map((k, j) => k + glow * 22 * [1.2, 0.9, 1.6][j])
    if (ghost(gx, gy)) {
      c = grad((gx + gy) / 200 * 1.1 - 0.05)
      if (ellipse(gx, gy, 38, 48, 6.5, 8.5) || ellipse(gx, gy, 62, 48, 6.5, 8.5) || smile(gx, gy)) c = [21, 21, 31]
      if (ellipse(gx, gy, 40, 45, 2.2, 2.2) || ellipse(gx, gy, 64, 45, 2.2, 2.2)) c = [240, 240, 250]
    }
    acc = acc.map((k, j) => k + c[j])
  }
  px[i] = acc[0] / (SS * SS); px[i + 1] = acc[1] / (SS * SS); px[i + 2] = acc[2] / (SS * SS); px[i + 3] = 255
}
const raw = Buffer.alloc((S * 4 + 1) * S)
for (let y = 0; y < S; y++) { raw[y * (S * 4 + 1)] = 0; px.copy(raw, y * (S * 4 + 1) + 1, y * S * 4, (y + 1) * S * 4) }
const crcT = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0 })
const crc = b => { let c = 0xffffffff; for (const v of b) c = crcT[(c ^ v) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0 }
const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]) }
const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(S, 0); ihdr.writeUInt32BE(S, 4); ihdr[8] = 8; ihdr[9] = 6
writeFileSync(process.argv[2] ?? 'icon.png', Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]))
