// Tolerant parser for Claude Code JSONL transcripts. The format isn't a stable public API,
// so unknown record types are kept and rendered generically instead of breaking the view.

export type Item =
  | { kind: 'user'; id: string; ts?: string; text: string; images: number }
  | { kind: 'command'; id: string; ts?: string; name: string; args: string; output?: string }
  | { kind: 'text'; id: string; ts?: string; text: string; model?: string }
  | { kind: 'thinking'; id: string; ts?: string; text: string }
  | { kind: 'tool'; id: string; ts?: string; name: string; input: any; result?: { text: string; isError: boolean; raw?: any }; sidechain: boolean }
  | { kind: 'system'; id: string; ts?: string; text: string; tone?: 'info' | 'warn' | 'muted' }
  | { kind: 'unknown'; id: string; ts?: string; type: string; raw: any }

// Metadata records we understand and intentionally don't render.
const META = new Set([
  'mode', 'permission-mode', 'session-owner', 'atis-latch', 'file-history-snapshot', 'file-history-delta',
  'api-request', 'api-request-blob', 'api-request-shape', 'data-flow-records', 'data-flow-incomplete', 'last-prompt',
  'ai-title', 'custom-title', 'summary', 'tools-used', 'queue-operation', 'cost-state', 'derived-from', 'attachment',
  'progress', 'agent-name', 'tag', 'pr-link',
])

const tagRe = (t: string) => new RegExp(`<${t}>([\\s\\S]*?)</${t}>`)

function blockText(b: any): string {
  if (typeof b === 'string') return b
  if (Array.isArray(b)) return b.map(blockText).filter(Boolean).join('\n')
  if (b?.type === 'text') return b.text ?? ''
  if (b?.type === 'image') return '[image]'
  return ''
}

export class Transcript {
  items: Item[] = []
  title = ''
  cost = 0
  context = 0
  model = ''
  private seen = new Set<string>()
  private tools = new Map<string, Extract<Item, { kind: 'tool' }>>()
  private lastCommand: Extract<Item, { kind: 'command' }> | null = null

  add(lines: string[]): boolean {
    let changed = false
    for (const line of lines) {
      let r: any
      try { r = JSON.parse(line) } catch { continue }
      // Records reference each other's ids (e.g. a file-history-snapshot carries the *user prompt's*
      // uuid as its messageId and is written just before it), so de-duplicate per record type.
      const key = r.uuid ? `${r.type}:${r.uuid}` : r.messageId ? `${r.type}:m:${r.messageId}` : null
      if (key) {
        if (this.seen.has(key)) continue
        this.seen.add(key)
      }
      if (this.ingest(r)) changed = true
    }
    return changed
  }

  private push(i: Item) { this.items.push(i) }

  private ingest(r: any): boolean {
    const type: string = r.type ?? ''
    const id: string = r.uuid ?? `${type}-${this.items.length}`
    const ts: string | undefined = r.timestamp
    if (type === 'ai-title' && r.aiTitle) { this.title = r.aiTitle; return true }
    if (type === 'custom-title' && (r.customTitle || r.title)) { this.title = r.customTitle || r.title; return true }
    if (type === 'cost-state' && typeof r.totalCostUSD === 'number') { this.cost = r.totalCostUSD; return true }
    if (META.has(type)) return false

    if (type === 'user') {
      if (r.isMeta) return false
      const content = r.message?.content
      const sidechain = !!r.isSidechain
      if (Array.isArray(content) && content.some((b: any) => b?.type === 'tool_result')) {
        for (const b of content) {
          if (b?.type !== 'tool_result') continue
          const t = this.tools.get(b.tool_use_id)
          const text = typeof b.content === 'string' ? b.content : blockText(b.content)
          if (t) t.result = { text, isError: !!b.is_error, raw: r.toolUseResult }
        }
        return true
      }
      if (sidechain) return false
      // pasted text is wrapped by Claude Code; it's still the user's own message
      const text = blockText(content).replace(/<pasted_content\b[^>]*>\n?/g, '').replace(/\n?<\/pasted_content>/g, '').trim()
      if (!text) return false
      const cmd = text.match(tagRe('command-name'))
      if (cmd) {
        const item = { kind: 'command' as const, id, ts, name: cmd[1].trim(), args: (text.match(tagRe('command-args'))?.[1] ?? '').trim() }
        this.lastCommand = item
        this.push(item)
        return true
      }
      const out = text.match(tagRe('local-command-stdout')) ?? text.match(tagRe('local-command-stderr'))
      if (out) {
        if (this.lastCommand && !this.lastCommand.output) this.lastCommand.output = out[1].trim()
        else this.push({ kind: 'system', id, ts, text: out[1].trim(), tone: 'muted' })
        return true
      }
      if (text.startsWith('[Request interrupted')) { this.push({ kind: 'system', id, ts, text: 'Interrupted', tone: 'warn' }); return true }
      if (text.startsWith('<task-notification>')) {
        const summary = text.match(tagRe('summary'))?.[1] ?? 'Background task update'
        this.push({ kind: 'system', id, ts, text: summary, tone: 'info' }); return true
      }
      if (text.startsWith('<') && !text.startsWith('<!')) {
        // other harness-injected blocks: show a muted one-liner
        const tag = text.match(/^<([\w-]+)/)?.[1] ?? 'system'
        if (tag === 'system-reminder') return false
        this.push({ kind: 'system', id, ts, text: tag.replace(/-/g, ' '), tone: 'muted' }); return true
      }
      const images = Array.isArray(content) ? content.filter((b: any) => b?.type === 'image').length : 0
      this.push({ kind: 'user', id, ts, text: text.replace(/\[image\]\n?/g, ''), images })
      return true
    }

    if (type === 'assistant') {
      const m = r.message ?? {}
      if (m.model && m.model !== '<synthetic>') this.model = m.model
      const u = m.usage
      if (u && !r.isSidechain) this.context = (u.input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.output_tokens ?? 0)
      const blocks: any[] = Array.isArray(m.content) ? m.content : [{ type: 'text', text: String(m.content ?? '') }]
      blocks.forEach((b, i) => {
        const bid = `${id}:${i}`
        if (b.type === 'text' && b.text?.trim()) {
          if (r.isSidechain) return
          if (m.model === '<synthetic>' && /No response requested/i.test(b.text)) return
          this.push({ kind: 'text', id: bid, ts, text: b.text, model: m.model })
        } else if (b.type === 'thinking' || b.type === 'redacted_thinking') {
          if (r.isSidechain) return
          this.push({ kind: 'thinking', id: bid, ts, text: b.thinking ?? '' })
        } else if (b.type === 'tool_use' || b.type === 'server_tool_use') {
          const t = { kind: 'tool' as const, id: b.id ?? bid, ts, name: b.name ?? 'tool', input: b.input ?? {}, sidechain: !!r.isSidechain }
          this.tools.set(t.id, t)
          if (!r.isSidechain) this.push(t)
        }
      })
      return true
    }

    if (type === 'system') {
      if (r.subtype === 'turn_duration' && r.durationMs) {
        this.push({ kind: 'system', id, ts, text: `Worked for ${fmtDuration(r.durationMs)}`, tone: 'muted' }); return true
      }
      if (r.subtype === 'compact_boundary' || /compact/i.test(r.content ?? '')) {
        this.push({ kind: 'system', id, ts, text: 'Conversation compacted', tone: 'info' }); return true
      }
      if (r.content && typeof r.content === 'string' && r.level !== 'debug') {
        this.push({ kind: 'system', id, ts, text: r.content.replace(/\x1b\[[0-9;]*m/g, '').slice(0, 300), tone: r.level === 'error' ? 'warn' : 'muted' }); return true
      }
      return false
    }

    if (!type) return false
    this.push({ kind: 'unknown', id, ts, type, raw: r })
    return true
  }
}

export function fmtDuration(ms: number) {
  const s = Math.round(ms / 1000)
  if (s < 60) return `${s}s`
  const m = Math.floor(s / 60)
  if (m < 60) return `${m}m ${s % 60}s`
  return `${Math.floor(m / 60)}h ${m % 60}m`
}

/** A short label for a tool call, shown on tool cards and in the thinking indicator. */
export function toolLabel(name: string, input: any): string {
  const s = (k: string) => (typeof input?.[k] === 'string' ? input[k] : '')
  const short = (p: string) => p.split('/').slice(-2).join('/')
  switch (name) {
    case 'Bash': return s('description') || s('command')
    case 'Read': case 'Write': case 'Edit': case 'MultiEdit': case 'NotebookEdit': return short(s('file_path') || s('notebook_path'))
    case 'Grep': return s('pattern')
    case 'Glob': return s('pattern')
    case 'WebSearch': return s('query')
    case 'WebFetch': return s('url')
    case 'Task': case 'Agent': return s('description')
    case 'TodoWrite': return `${(input?.todos ?? []).length} todos`
    default: return s('url') || s('action') || s('description') || s('query') || ''
  }
}

export function toolIcon(name: string): string {
  if (name.startsWith('mcp__claude-in-chrome') || name.startsWith('mcp__playwright')) return '🌐'
  if (name.startsWith('mcp__ghostteam') || name.startsWith('mcp__hive')) return '👻'
  if (name.startsWith('mcp__')) return '🔌'
  return ({
    Bash: '⌘', Read: '📖', Write: '✍️', Edit: '✏️', MultiEdit: '✏️', NotebookEdit: '📓', Grep: '🔎', Glob: '🗂️',
    WebSearch: '🔍', WebFetch: '🌍', Task: '🤖', Agent: '🤖', TodoWrite: '☑️', Skill: '✨',
  } as Record<string, string>)[name] ?? '🔧'
}

export function prettyToolName(name: string): string {
  if (name.startsWith('mcp__')) {
    const [, server, ...rest] = name.split('__')
    return `${server.replace('claude-in-chrome', 'Chrome')} · ${rest.join('__').replace(/_/g, ' ')}`
  }
  return name
}
