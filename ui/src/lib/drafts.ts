// Unsent chat-box text, per chat box, so it's still there when you come back.
type Att = { path: string; dir: boolean }
type Draft = { text: string; attachments: Att[] }
const KEY = 'hive.drafts'
const drafts: Record<string, Draft> = (() => { try { return JSON.parse(localStorage.getItem(KEY) ?? '{}') } catch { return {} } })()
let timer = 0

export function loadDraft(key: string): Draft {
  const d = drafts[key]
  return { text: d?.text ?? '', attachments: [...(d?.attachments ?? [])] }
}

export function saveDraft(key: string, text: string, attachments: Att[]) {
  if (!text.trim() && !attachments.length) delete drafts[key]
  else drafts[key] = { text, attachments: [...attachments] }
  clearTimeout(timer)
  timer = window.setTimeout(() => localStorage.setItem(KEY, JSON.stringify(drafts)), 300)
}
