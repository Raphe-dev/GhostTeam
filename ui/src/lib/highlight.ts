// Syntax-highlight a whole file and return one HTML string per line (spans that cross a line
// break, like block comments, are closed and reopened so every line stands alone).
import hljs from 'highlight.js/lib/common'

const ALIAS: Record<string, string> = { vue: 'xml', svelte: 'xml', htm: 'xml', svg: 'xml', toml: 'ini', zsh: 'bash', fish: 'bash', mdx: 'markdown', jsonc: 'json', lock: 'plaintext' }

export function langFor(path: string): string | null {
  const name = path.split('/').pop() ?? ''
  if (/^(Makefile|makefile|GNUmakefile)$/.test(name)) return 'makefile'
  if (/^Dockerfile/.test(name)) return 'dockerfile'
  const ext = name.includes('.') ? name.split('.').pop()!.toLowerCase() : ''
  const lang = ALIAS[ext] ?? ext
  return lang && hljs.getLanguage(lang) ? lang : null
}

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

export function highlightLines(code: string, path: string): string[] {
  const lang = langFor(path)
  if (!lang || code.length > 400_000) return code.split('\n').map(esc)
  const html = hljs.highlight(code, { language: lang, ignoreIllegals: true }).value
  const out: string[] = []
  const open: string[] = [] // currently open <span ...> tags
  let line = ''
  for (const tok of html.split(/(<span[^>]*>|<\/span>|\n)/)) {
    if (!tok) continue
    if (tok === '\n') {
      out.push(line + '</span>'.repeat(open.length))
      line = open.join('')
    } else if (tok.startsWith('<span')) { open.push(tok); line += tok }
    else if (tok === '</span>') { open.pop(); line += tok }
    else line += tok
  }
  out.push(line + '</span>'.repeat(open.length))
  return out
}
