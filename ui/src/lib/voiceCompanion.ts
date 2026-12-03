// While voice is on for a bot: say "on it" when it starts, give short spoken updates while it works
// (its own in-between messages first, else what kind of tool it's using), and read its reply when it's done.
import { watch, type Ref } from 'vue'
import type { Item } from '@/lib/transcript'
import { ackPhrase, detectLang, firstSentence, isVoiceOn, phrase, speak, speakable, stopSpeaking, toolPhrase, voice, type Lang } from '@/lib/voice'

const UPDATE_GAP = 9_000 // never two updates closer than this
const QUIET_GAP = 22_000 // say something at least this often while it works

export function useVoiceCompanion(opts: { bot: Ref<string>; items: Ref<Item[]>; status: Ref<string>; tool: Ref<string | null | undefined> }) {
  const spoken = new Set<string>()
  let lastSaid = 0
  let lastTool = ''
  let needsSaid = false
  let timer = 0
  let pendingMid = 0
  /** you stopped it: don't read out what it had so far */
  let hushed = false

  const on = () => isVoiceOn(opts.bot.value)
  const lang = (): Lang => {
    // the language you just spoke, else that of your last message
    if (Date.now() - voice.langAt < 120_000) return voice.lang
    const lastUser = [...opts.items.value].reverse().find(i => i.kind === 'user') as any
    return lastUser?.text ? detectLang(lastUser.text) : voice.lang
  }
  const say = (t: string, kind: 'reply' | 'update' = 'update') => { lastSaid = Date.now(); speak(t, kind, kind === 'update' ? lang() : undefined) }
  /** bot messages since your last message */
  const turnTexts = () => {
    const out: Extract<Item, { kind: 'text' }>[] = []
    for (let i = opts.items.value.length - 1; i >= 0; i--) {
      const it = opts.items.value[i]
      if (it.kind === 'user') break
      if (it.kind === 'text') out.unshift(it)
    }
    return out
  }
  const markAll = () => { spoken.clear(); for (const it of opts.items.value) spoken.add(it.id) }

  // a different bot (or the chat reloading): only what happens from now on is spoken
  watch(opts.bot, () => { markAll(); stopTimer() }, { immediate: true })
  watch(() => voice.on.includes(opts.bot.value), v => { if (v) markAll() })

  function stopTimer() { clearInterval(timer); timer = 0; clearTimeout(pendingMid) }

  watch(opts.status, (s, prev) => {
    if (!on()) return
    if (s === 'working' && prev !== 'working' && prev !== 'needs_you') {
      hushed = false
      needsSaid = false
      lastTool = ''
      say(ackPhrase(lang()))
      clearInterval(timer)
      // keep the conversation alive: a short line now and then while it works
      timer = window.setInterval(() => {
        if (!on() || opts.status.value !== 'working') return
        const quiet = Date.now() - lastSaid
        const tool = opts.tool.value ?? ''
        if ((tool && tool !== lastTool && quiet > UPDATE_GAP) || quiet > QUIET_GAP) {
          lastTool = tool
          say(toolPhrase(tool, lang()))
        }
      }, 1500)
    }
    if (s === 'needs_you' && !needsSaid) { needsSaid = true; say(phrase('needs', lang()), 'reply') }
    if (s === 'idle' && (prev === 'working' || prev === 'needs_you')) {
      stopTimer()
      // the reply can land in the transcript just after the bot reports it's done
      let tries = 0
      const read = () => {
        const fresh = turnTexts().filter(t => !spoken.has(t.id + ':full'))
        const last = fresh[fresh.length - 1]
        if (!last && tries++ < 6) return void setTimeout(read, 500)
        for (const t of turnTexts()) { spoken.add(t.id); spoken.add(t.id + ':full') }
        if (last && on() && !hushed) say(speakable(last.text), 'reply')
      }
      setTimeout(read, 400)
    }
  })

  // the bot's own in-between messages ("I'll check the repo first…") make the best updates
  watch(() => opts.items.value.length, () => {
    if (!on() || opts.status.value !== 'working') return
    const t = turnTexts().filter(x => !spoken.has(x.id)).pop()
    if (!t) return
    spoken.add(t.id)
    clearTimeout(pendingMid)
    // wait a beat: if this turns out to be the final reply, it's read in full instead
    pendingMid = window.setTimeout(() => {
      if (opts.status.value === 'working' && !hushed && Date.now() - lastSaid > UPDATE_GAP / 2) say(firstSentence(t.text))
    }, 2500)
  })

  /** Silence now, and skip reading this turn's reply (you interrupted or stopped the bot). */
  function hush() { hushed = true; stopTimer(); stopSpeaking() }

  return { stop: stopTimer, hush }
}
