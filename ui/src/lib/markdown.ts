import MarkdownIt from 'markdown-it'
import hljs from 'highlight.js/lib/common'

const md = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: false,
  highlight(code: string, lang: string): string {
    try {
      const out = lang && hljs.getLanguage(lang) ? hljs.highlight(code, { language: lang, ignoreIllegals: true }).value : md.utils.escapeHtml(code)
      return `<pre><code class="hljs">${out}</code></pre>`
    } catch {
      return ''
    }
  },
})

// Obsidian-style [[wikilinks]] → clickable spans (handled by the host component)
md.inline.ruler.before('link', 'wikilink', (state: any, silent: boolean) => {
  const src = state.src.slice(state.pos)
  const m = src.match(/^\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/)
  if (!m) return false
  if (!silent) {
    const t = state.push('html_inline', '', 0)
    const target = md.utils.escapeHtml(m[1].trim())
    t.content = `<a class="wikilink" data-wikilink="${target}">${md.utils.escapeHtml((m[2] ?? m[1]).trim())}</a>`
  }
  state.pos += m[0].length
  return true
})

// task list checkboxes
md.core.ruler.after('inline', 'tasks', (state: any) => {
  for (const tok of state.tokens) {
    if (tok.type !== 'inline' || !tok.children?.length) continue
    const first = tok.children[0]
    if (first.type === 'text' && /^\[[ xX]\]\s/.test(first.content)) {
      const checked = first.content[1] !== ' '
      first.content = first.content.slice(4)
      const box = new state.Token('html_inline', '', 0)
      box.content = `<input type="checkbox" disabled ${checked ? 'checked' : ''}>`
      tok.children.unshift(box)
    }
  }
})

export function renderMarkdown(src: string): string {
  return md.render(src ?? '')
}

export function stripFrontmatter(src: string): { meta: string | null; body: string } {
  const m = src.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/)
  if (!m) return { meta: null, body: src }
  return { meta: m[1], body: src.slice(m[0].length) }
}
