// Reads the plan limits out of Claude Code's `/usage` screen (rendered text lines).
//   Current session
//   ██████                     12% used
//   Resets 3:49am (America/Toronto)
//   Current week (all models)
//   ████████████████████████▌  99% used
//   Resets Dec 2 at 7:59am (America/Toronto)
import type { Limit, Limits } from './api'

const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec']

/** "3:49am (America/Toronto)", "Dec 2 at 7:59am", "8am" → unix seconds (next such moment, local time). */
export function parseReset(text: string, now = new Date()): number | null {
  const m = text.match(/(?:([A-Za-z]{3})[a-z]*\.? (\d{1,2})(?:,? \d{4})?,? (?:at )?)?(\d{1,2})(?::(\d{2}))?\s*(am|pm)/i)
  if (!m) return null
  let h = Number(m[3]) % 12
  if (m[5].toLowerCase() === 'pm') h += 12
  const d = new Date(now)
  d.setSeconds(0, 0)
  d.setHours(h, Number(m[4] ?? 0))
  if (m[1]) {
    const mon = MONTHS.indexOf(m[1].toLowerCase())
    if (mon < 0) return null
    d.setMonth(mon, Number(m[2]))
    if (d.getTime() < now.getTime() - 86400e3) d.setFullYear(d.getFullYear() + 1)
  } else if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1)
  return Math.floor(d.getTime() / 1000)
}

export function parseUsageScreen(lines: string[], now = new Date()): Limits | null {
  const out: Limits = { five_hour: null, seven_day: null, other: {}, updated: now.getTime(), from: 'check' }
  let found = false
  for (let i = 0; i < lines.length; i++) {
    const pm = lines[i].match(/(\d+(?:\.\d+)?)%\s*used/)
    if (!pm) continue
    let j = i - 1
    while (j >= 0 && !lines[j].trim()) j--
    // the title is the line above the bar (the bar may share the line with the title on narrow screens)
    const title = (lines[i].replace(/[█▉▊▋▌▍▎▏░▒▓\s]+\d.*$/, '').trim() || (lines[j] ?? '')).trim()
    const next = lines.slice(i + 1, i + 3).find(l => /^\s*Resets\b/i.test(l))
    const resets_text = next?.trim().replace(/^Resets\s+/i, '')
    const l: Limit = { used_percentage: Number(pm[1]), resets_at: resets_text ? parseReset(resets_text, now) : null, resets_text }
    const t = title.toLowerCase()
    if (/current session|5.?hour/.test(t)) out.five_hour = l
    else if (/week/.test(t) && /all models|^current week$/.test(t)) out.seven_day = l
    else out.other[title.replace(/^current\s+/i, '') || `limit ${i}`] = l
    found = true
  }
  return found ? out : null
}
