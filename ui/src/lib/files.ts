// Which files are documents (read them in the Files tab) vs code (review them in the Diff tab).
const DOCS = new Set(['md', 'mdx', 'markdown', 'txt', 'text', 'rst', 'adoc', 'org', 'csv', 'tsv', 'log', 'pdf', 'png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'ico', 'docx', 'xlsx', 'pptx', 'rtf'])
export const ext = (p: string) => (p.split('/').pop()?.match(/\.([^.]+)$/)?.[1] ?? '').toLowerCase()
export const isDocFile = (p: string) => DOCS.has(ext(p)) || /(^|\/)(README|LICENSE|CHANGELOG|NOTES|TODO)$/i.test(p)
export const isMarkdown = (p: string) => ['md', 'mdx', 'markdown'].includes(ext(p))
export const baseName = (p: string) => p.split('/').filter(Boolean).pop() ?? p
