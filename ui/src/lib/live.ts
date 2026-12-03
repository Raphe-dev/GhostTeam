// Reads what Claude Code is drawing right now (from the session's xterm buffer) so the chat can show
// the reply while it's being written. The transcript only gets the message once it's complete.
//
// Screen layout (Claude Code 2.1.x):
//   ⏺ First line of the reply…          ← assistant block, continuation lines indented by 2
//     more text
//   ✻ Razzmatazzing… (12s · ↓ 340 tokens) ← activity line while busy
//   ──────────────
//   ❯                                      ← input box
//   ──────────────

export interface Live {
  /** the reply being written, as rendered text (markdown already applied by Claude Code) */
  text: string | null
  /** Claude Code's own activity verb, e.g. "Razzmatazzing…" */
  verb: string | null
  /** output tokens so far, e.g. "340" or "1.2k" */
  tokens: string | null
}

interface BufferLike { length: number; getLine(i: number): { translateToString(trim?: boolean): string } | undefined }

const isRule = (l: string) => /^─{8,}/.test(l)
const SPINNER = /^[✻✶✳✢✽·*∗]\s+(\S.*)$/
const TOOL_CALL = /^(?:[A-Z][A-Za-z]+|[\w-]+ \(MCP\))(?:\(|$)/
// Claude Code's collapsed tool groups: "Calling ghostteam 5 times… (ctrl+o to expand)", "Read 3 files (ctrl+o…)",
// "Searched for 2 patterns". Their ⏺ blinks while running, so treating them as prose made the chat flicker.
const TOOL_SUMMARY = /\(ctrl\+o to expand\)|^(?:Calling|Called|Reading|Read|Searching|Searched|Listing|Listed|Writing|Wrote|Running|Ran|Fetching|Fetched|Editing|Edited)\b.*\b\d+\s+(?:times?|files?|patterns?|directories|commands?|pages?|tools?)\b/

export function readLive(buf: BufferLike, cols: number): Live {
  const out: Live = { text: null, verb: null, tokens: null }
  const end = buf.length
  const lines: string[] = []
  for (let i = Math.max(0, end - 400); i < end; i++) lines.push(buf.getLine(i)?.translateToString(true) ?? '')
  // the input box: two horizontal rules near the bottom; everything above the upper one is the conversation
  let i = lines.length - 1
  while (i >= 0 && !isRule(lines[i])) i--
  i--
  while (i >= 0 && !isRule(lines[i])) i--
  if (i < 0) return out
  const region = lines.slice(0, i)
  while (region.length && !region[region.length - 1].trim()) region.pop()

  // activity line (only while busy: finished ones read "✻ Churned for 2s")
  const last = region[region.length - 1] ?? ''
  const sp = last.match(SPINNER)
  if (sp && sp[1].includes('…')) {
    out.verb = sp[1].slice(0, sp[1].indexOf('…') + 1).trim()
    const tk = sp[1].match(/↓\s*([\d.,]+\s*k?)\s*tokens/)
    if (tk) out.tokens = tk[1].replace(/\s/g, '')
  }

  // the last assistant block
  let j = region.length - 1
  while (j >= 0 && !region[j].startsWith('⏺ ')) {
    if (/^\S/.test(region[j]) && !SPINNER.test(region[j])) return out // something else (prompt, tool output header…) came after
    j--
  }
  if (j < 0) return out
  const first = region[j].slice(2)
  if (TOOL_CALL.test(first) || TOOL_SUMMARY.test(first)) return out // a tool call, not prose
  const body: string[] = [first]
  for (let k = j + 1; k < region.length; k++) {
    const l = region[k]
    if (l && !l.startsWith('  ')) break
    body.push(l.slice(2))
  }
  while (body.length && !body[body.length - 1].trim()) body.pop()

  // undo Claude Code's word-wrapping: a line that ran (nearly) to the edge continues on the next
  const width = cols - 2
  const merged: string[] = []
  for (const l of body) {
    const prev = merged[merged.length - 1]
    const listy = /^\s*(?:[-*•]|\d+[.)])\s/.test(l)
    if (prev !== undefined && prev.trim() && l.trim() && !listy && prev.length >= width - 14 && !/^\s{2,}/.test(l)) {
      merged[merged.length - 1] = prev + ' ' + l.trim()
    } else merged.push(l)
  }
  out.text = merged.join('\n').trim() || null
  return out
}

/** Loose comparison between rendered screen text and the transcript's markdown. */
export function sameStart(rendered: string, markdown: string) {
  const n = (s: string) => s.replace(/[*_`#>\[\]()~|-]/g, '').replace(/\s+/g, ' ').trim().slice(0, 48).toLowerCase()
  return n(rendered) === n(markdown) || (n(rendered).length > 12 && n(markdown).startsWith(n(rendered).slice(0, 24)))
}
