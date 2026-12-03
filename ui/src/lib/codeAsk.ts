// "Chat about this": turns a selection in the diff panel into a message with its context.

export interface CodeRef {
  /** path as the bot should see it */
  path: string
  /** first and last line, in the file as it is now (or as it was, for removed lines) */
  from: number
  to: number
  /** the selected lines, verbatim; in a diff they keep their +/- markers */
  snippet: string
  kind: 'code' | 'diff'
  /** only removed lines were selected: numbers refer to the old version */
  old?: boolean
  /** removed lines are included too, which have no number in the current file */
  around?: boolean
}

const LANG: Record<string, string> = {
  ts: 'ts', tsx: 'tsx', js: 'js', jsx: 'jsx', mjs: 'js', vue: 'vue', rs: 'rust', py: 'python', go: 'go', rb: 'ruby', java: 'java',
  kt: 'kotlin', swift: 'swift', c: 'c', h: 'c', cpp: 'cpp', cs: 'csharp', php: 'php', css: 'css', scss: 'scss', html: 'html',
  json: 'json', yml: 'yaml', yaml: 'yaml', toml: 'toml', md: 'markdown', sh: 'bash', sql: 'sql',
}
const langOf = (path: string) => LANG[path.split('.').pop()?.toLowerCase() ?? ''] ?? ''

/** "`src/app.ts`, lines 12–18" */
export function refLabel(r: CodeRef) {
  const lines = (r.around ? 'around ' : '') + (r.from === r.to ? `line ${r.from}` : `lines ${r.from}–${r.to}`)
  return `\`${r.path}\`, ${lines}${r.old ? ' (before the change)' : ''}`
}

export function refBlock(r: CodeRef) {
  const fence = r.snippet.includes('```') ? '````' : '```'
  const head = r.kind === 'diff' ? `In the current changes to ${refLabel(r)}:` : `In ${refLabel(r)}:`
  return `${head}\n${fence}${r.kind === 'diff' ? 'diff' : langOf(r.path)}\n${r.snippet}\n${fence}`
}

/** The message sent to the bot. */
export function askMessage(r: CodeRef, request: string) {
  return `${refBlock(r)}\n\n${request.trim()}`
}
