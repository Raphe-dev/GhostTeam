export function ago(ts: number | string | undefined | null): string {
  if (!ts) return ''
  const t = typeof ts === 'string' ? Date.parse(ts) : ts
  const s = Math.max(0, Math.round((Date.now() - t) / 1000))
  if (s < 45) return 'just now'
  if (s < 3600) return `${Math.round(s / 60)}m ago`
  if (s < 86400) return `${Math.round(s / 3600)}h ago`
  if (s < 86400 * 7) return `${Math.round(s / 86400)}d ago`
  return new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

export function compact(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)}B`
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)}M`
  if (n >= 1e4) return `${Math.round(n / 1e3)}k`
  if (n >= 1e3) return `${(n / 1e3).toFixed(1)}k`
  return String(Math.round(n))
}

export function usd(n: number): string {
  return n >= 100 ? `$${Math.round(n).toLocaleString()}` : `$${n.toFixed(2)}`
}

export function elapsed(since: number, now = Date.now()): string {
  const s = Math.max(0, Math.floor((now - since) / 1000))
  if (s < 60) return `${s}s`
  const m = Math.floor(s / 60)
  return m < 60 ? `${m}m ${String(s % 60).padStart(2, '0')}s` : `${Math.floor(m / 60)}h ${m % 60}m`
}

export function projectName(p: string): string {
  if (!p) return ''
  const parts = p.split(/[\\/]/).filter(Boolean)
  return parts[parts.length - 1] ?? p
}

export function modelShort(m?: string | null): string {
  if (!m) return ''
  return m.replace(/^claude-/, '').replace(/-\d{8}$/, '').replace(/-(\d)-(\d)$/, ' $1.$2').replace(/-(\d)$/, ' $1')
}

export const STATUS_LABEL: Record<string, string> = {
  stopped: 'Offline', starting: 'Starting', idle: 'Ready', working: 'Working', needs_you: 'Needs you', limited: 'Usage limit',
}
export const STATUS_COLOR: Record<string, string> = {
  stopped: '#5c6370', starting: '#61afef', idle: '#98c379', working: '#c678dd', needs_you: '#e5c07b', limited: '#d19a66',
}

// Rotating verbs for the thinking indicator ✨
export const THINKING_VERBS = [
  'Thinking', 'Pondering', 'Weaving', 'Reasoning', 'Connecting dots', 'Sketching', 'Composing', 'Untangling',
  'Synthesizing', 'Mulling', 'Crafting', 'Brewing', 'Exploring', 'Distilling', 'Considering',
]
