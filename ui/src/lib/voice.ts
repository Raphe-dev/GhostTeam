// Voice chat: speech-to-text runs locally (whisper.cpp in the app); bots answer out loud with Pocket TTS, also local.
import { reactive } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { api } from '@/lib/api'

export type Lang = 'en' | 'fr'

export const voice = reactive({
  ready: false,
  downloading: false,
  downloaded: 0,
  total: 0,
  /** which composer is recording (one at a time) */
  recording: null as string | null,
  transcribing: false,
  level: 0,
  /** the language you last spoke, for the bot's spoken updates */
  lang: (localStorage.getItem('hive.voiceLang') as Lang) || 'en',
  langAt: 0,
  error: '',
  speaking: false,
  /** the last recording was pure silence: the OS is blocking the mic */
  micBlocked: false,
  /** bots whose replies are read aloud */
  on: JSON.parse(localStorage.getItem('hive.voiceOn') ?? '[]') as string[],
})

let inited = false
export async function initVoice() {
  if (inited) return
  inited = true
  await refreshStatus()
  void initSpeech()
  listen<[number, number]>('voice-download', e => { voice.downloaded = e.payload[0]; voice.total = e.payload[1] })
  listen<number>('voice-level', e => { voice.level = e.payload })
}
async function refreshStatus() {
  const s = await api.voiceStatus().catch(() => null)
  if (s) Object.assign(voice, { ready: s.model_ready, downloading: s.downloading, downloaded: s.downloaded, total: s.total })
}

export async function downloadModel() {
  voice.error = ''
  voice.downloading = true
  try { await api.voiceDownload() } catch (e) { voice.error = String(e) }
  voice.downloading = false
  await refreshStatus()
}

export async function startRecording(owner: string) {
  voice.error = ''
  stopSpeaking()
  try { await api.voiceStart(); voice.recording = owner } catch (e) { voice.error = String(e) }
}

/** Stops the mic and returns what was said ('' if nothing / cancelled). */
export async function stopRecording(cancel = false, hints = ''): Promise<string> {
  if (!voice.recording) return ''
  voice.recording = null
  voice.level = 0
  voice.transcribing = !cancel
  try {
    const h = await api.voiceStop(cancel, hints)
    if (!cancel) voice.micBlocked = h.blocked
    if (h.lang === 'fr' || h.lang === 'en') { voice.lang = h.lang; voice.langAt = Date.now(); localStorage.setItem('hive.voiceLang', h.lang) }
    return h.text
  } catch (e) { voice.error = String(e); return '' } finally { voice.transcribing = false }
}

export const isVoiceOn = (bot: string) => voice.on.includes(bot)
export function setVoiceOn(bot: string, on: boolean) {
  voice.on = on ? [...new Set([...voice.on, bot])] : voice.on.filter(b => b !== bot)
  localStorage.setItem('hive.voiceOn', JSON.stringify(voice.on))
  if (!on) stopSpeaking()
  syncSpoken()
}
/** Tells the app which bots should write replies for listening (voice on + the setting). */
export function syncSpoken() {
  api.setSpokenBots(speech.spokenStyle ? voice.on : []).catch(() => {})
}

// ── speaking ──
// Bots speak with Pocket TTS (Kyutai's neural voices, running locally; set up in Settings › Voice).
export type Gender = 'female' | 'male'
/** Pocket TTS's built-in voices (each works in every language), by how they sound */
export const POCKET_VOICES: Record<Gender, string[]> = {
  female: ['anna', 'azelma', 'caro_davy', 'cosette', 'eponine', 'estelle', 'eve', 'fantine', 'jane', 'mary', 'vera'],
  male: ['alba', 'bill_boerst', 'charles', 'george', 'javert', 'jean', 'marius', 'michael', 'paul', 'peter_yearsley', 'stuart_bell'],
}
const DEFAULT_VOICE: Record<Gender, { en: string; fr: string }> = { female: { en: 'eve', fr: 'estelle' }, male: { en: 'alba', fr: 'marius' } }
export const voiceLabel = (v: string) => v.split('_').map(w => w[0].toUpperCase() + w.slice(1)).join(' ')

export const speech = reactive({
  /** playback speed; engineers like it brisk */
  rate: Number(localStorage.getItem('hive.ttsRate')) || 1.3,
  gender: (localStorage.getItem('hive.ttsGender') as Gender) || 'male',
  voiceEn: localStorage.getItem('hive.ttsVoiceEn') || 'alba',
  voiceFr: localStorage.getItem('hive.ttsVoiceFr') || 'estelle',
  /** while 🔊 is on, ask the bot to write replies meant to be heard */
  spokenStyle: localStorage.getItem('hive.spokenStyle') !== '0',
  /** Pocket TTS has a build for this computer */
  available: true,
  installed: false,
  installing: false,
  /** languages whose Pocket TTS model is downloaded */
  models: [] as string[],
  /** language whose model is downloading/loading */
  preparing: '' as '' | Lang,
  got: 0,
  total: 0,
  diskBytes: 0,
  error: '',
})
// saved picks from before voices were sorted by gender: follow the English voice, fix the other to match
{
  const g: Gender = POCKET_VOICES.female.includes(speech.voiceEn) ? 'female' : 'male'
  if (!POCKET_VOICES[g].includes(speech.voiceEn)) speech.voiceEn = DEFAULT_VOICE[g].en
  if (!POCKET_VOICES[g].includes(speech.voiceFr)) speech.voiceFr = DEFAULT_VOICE[g].fr
  speech.gender = g
}
export function setSpeech(p: Partial<Pick<typeof speech, 'rate' | 'gender' | 'voiceEn' | 'voiceFr' | 'spokenStyle'>>) {
  Object.assign(speech, p)
  localStorage.setItem('hive.ttsRate', String(speech.rate))
  localStorage.setItem('hive.ttsGender', speech.gender)
  localStorage.setItem('hive.spokenStyle', speech.spokenStyle ? '1' : '0')
  if ('spokenStyle' in p) syncSpoken()
  localStorage.setItem('hive.ttsVoiceEn', speech.voiceEn)
  localStorage.setItem('hive.ttsVoiceFr', speech.voiceFr)
}
/** Switches to female or male voices (keeps your picks if they already match). */
export function setGender(g: Gender) {
  const keep = (v: string, d: string) => POCKET_VOICES[g].includes(v) ? v : d
  setSpeech({ gender: g, voiceEn: keep(speech.voiceEn, DEFAULT_VOICE[g].en), voiceFr: keep(speech.voiceFr, DEFAULT_VOICE[g].fr) })
}
export async function refreshSpeech() {
  const s = await api.ttsStatus().catch(() => null)
  if (s) Object.assign(speech, { available: s.available, installed: s.installed, installing: s.installing, models: s.models, diskBytes: s.disk_bytes })
}
let speechInited = false
async function initSpeech() {
  if (speechInited) return
  speechInited = true
  syncSpoken()
  listen<[string, number, number]>('tts-progress', e => { speech.got = e.payload[1]; speech.total = e.payload[2] })
  await refreshSpeech()
  // load the voice now so the first spoken line isn't late
  if (speech.installed && voice.on.length && speech.models.includes(voice.lang)) api.ttsPrepare(voice.lang).catch(() => {})
}

/** Downloads Pocket TTS (if needed) and the voice model for a language. */
export async function preparePocket(lang: Lang) {
  speech.error = ''
  try {
    if (!speech.installed) { speech.installing = true; await api.ttsInstall() }
    speech.installing = false
    speech.preparing = lang; speech.got = 0; speech.total = 0
    await api.ttsPrepare(lang)
    // each voice is fetched (≈6 MB) the first time it's used: do it now, so it also works offline later
    await api.ttsSpeak('Ok.', lang, lang === 'fr' ? speech.voiceFr : speech.voiceEn)
  } catch (e) { speech.error = String(e) } finally { speech.installing = false; speech.preparing = '' }
  await refreshSpeech()
}
export async function removePocket() {
  stopSpeaking()
  try { await api.ttsRemove() } catch (e) { speech.error = String(e) }
  await refreshSpeech()
}

export const canSpeak = typeof Audio !== 'undefined'

let gen = 0 // bumps on every stop: anything still loading for an older line is dropped
/** Pocket TTS is installed and has the model for this language */
export const canSpeakIn = (l: Lang) => speech.installed && speech.models.includes(l)

/** `reply` interrupts whatever is being said; `update` is dropped if something is already playing. */
export function speak(text: string, kind: 'reply' | 'update' = 'update', lang?: Lang) {
  if (!text.trim()) return
  if (kind === 'update' && voice.speaking) return
  const l = lang ?? detectLang(text)
  if (!canSpeakIn(l)) {
    // first time in this language: fetch its voice now, the next lines will be spoken
    if (speech.installed && !speech.preparing && !speech.installing) void preparePocket(l)
    return
  }
  stopSpeaking()
  void speakPocket(text, l, gen)
}

async function speakPocket(text: string, l: Lang, g: number) {
  voice.speaking = true
  const name = l === 'fr' ? speech.voiceFr : speech.voiceEn
  const chunks = chunkForSpeech(text)
  const fetch = (t: string) => api.ttsSpeak(t, l, name)
  let next = fetch(chunks[0])
  for (let i = 0; i < chunks.length; i++) {
    let wav: ArrayBuffer
    try { wav = await next } catch (e) {
      if (g !== gen) return
      speech.error = String(e)
      voice.speaking = false
      return
    }
    if (g !== gen) return
    if (i + 1 < chunks.length) next = fetch(chunks[i + 1]) // the next part renders while this one plays
    await play(wav)
    if (g !== gen) return
  }
  voice.speaking = false
}

// One shared player: a new part replaces the old one, so two voices can never overlap, and Stop always
// reaches what's playing.
let player: (HTMLAudioElement & { webkitPreservesPitch?: boolean }) | null = null
let settle: (() => void) | null = null

function play(wav: ArrayBuffer): Promise<void> {
  return new Promise(res => {
    settle?.()
    const a = (player ??= new Audio() as NonNullable<typeof player>)
    const url = URL.createObjectURL(new Blob([wav], { type: 'audio/wav' }))
    let done = false
    const finish = () => { if (done) return; done = true; if (settle === finish) settle = null; URL.revokeObjectURL(url); res() }
    settle = finish
    a.onended = () => { if (a.src === url) finish() }
    a.onerror = () => { if (a.src === url) finish() }
    a.src = url
    a.preservesPitch = true
    a.webkitPreservesPitch = true
    a.defaultPlaybackRate = a.playbackRate = speech.rate
    a.play().catch(() => { if (a.src === url && a.paused) finish() })
  })
}

export function stopSpeaking() {
  gen++
  if (player) { player.pause(); player.removeAttribute('src'); player.load() }
  settle?.()
  voice.speaking = false
}

/** A short first part (so speech starts quickly), then ~240-character groups of whole sentences. */
export function chunkForSpeech(text: string): string[] {
  const sentences = text.replace(/\s+/g, ' ').trim().split(/(?<=[.!?…])\s+/).filter(Boolean)
  const out: string[] = []
  for (const s of sentences) {
    const last = out[out.length - 1]
    if (last !== undefined && out.length > 1 && last.length + s.length < 240) out[out.length - 1] = last + ' ' + s
    else if (last !== undefined && out.length === 1 && last.length < 40 && last.length + s.length < 120) out[0] = last + ' ' + s
    else out.push(s)
  }
  return out.length ? out : [text]
}

/** Says a sample line with the current settings. */
export function testSpeech(lang: Lang) {
  speak(lang === 'fr'
    ? "D'accord, je m'en occupe. Je parcours le dépôt, je corrige le bug, puis je lance les tests."
    : "Got it, working on it. I'm reading through the repo, fixing the bug, then running the tests.", 'reply', lang)
}

const FR = /\b(le|la|les|des|une|est|pour|avec|je|tu|vous|et|que|qui|dans|pas|sur|du|au|ce|ça|mon|ton|son)\b/gi
const EN = /\b(the|and|is|for|with|you|to|of|that|it|this|are|on|in|your|my|be|was|will)\b/gi
export function detectLang(text: string): Lang {
  const fr = text.match(FR)?.length ?? 0
  const en = text.match(EN)?.length ?? 0
  return fr > en ? 'fr' : 'en'
}

/** Markdown → something worth hearing: no code, tables or links, and not too long. */
export function speakable(md: string, max = 700): string {
  // a reply written for voice mode keeps what must be seen (code, lists) after a line that is just ---
  const lines = md.split('\n')
  const cut = lines.findIndex((l, i) => i > 0 && /^\s*-{3,}\s*$/.test(l) && lines.slice(0, i).some(x => x.trim()))
  if (cut > 0) md = lines.slice(0, cut).join('\n')
  let t = md
    .replace(/```[\s\S]*?```/g, ' ')
    .split('\n').filter(l => !/^\s*\|/.test(l) && !/^\s*[-=]{3,}\s*$/.test(l)).join('\n')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, a, b) => b ?? a)
    .replace(/https?:\/\/\S+/g, '')
    .replace(/`([^`]{1,30})`/g, '$1')
    .replace(/`[^`]*`/g, '')
    .replace(/^\s*#{1,6}\s*/gm, '')
    .replace(/^\s*(?:[-*+]|\d+[.)])\s+/gm, '')
    .replace(/[*_~>#]/g, '')
    .replace(/[ \t]+/g, ' ')
    .replace(/\n{2,}/g, '\n')
    .trim()
  if (t.length > max) {
    const cut = t.slice(0, max)
    const end = Math.max(cut.lastIndexOf('. '), cut.lastIndexOf('.\n'), cut.lastIndexOf('! '), cut.lastIndexOf('? '))
    t = (end > max / 3 ? cut.slice(0, end + 1) : cut) + (detectLang(t) === 'fr' ? ' La suite est dans le chat.' : ' The rest is in the chat.')
  }
  return t
}

export function firstSentence(md: string): string {
  const t = speakable(md, 400).replace(/ (The rest is in the chat|La suite est dans le chat)\.$/, '')
  const m = t.match(/^[\s\S]{8,160}?[.!?:](?=\s|$)/)
  return (m ? m[0] : t.slice(0, 140)).replace(/:$/, '.').trim()
}

// ── short updates while a bot works ──
const P: Record<string, [string, string]> = {
  ack1: ['On it.', "J'm'en occupe."],
  ack2: ['Got it, working on it.', "D'accord, je m'en occupe."],
  ack3: ['Okay, let me look into it.', 'Ok, je regarde ça.'],
  read: ['Reading through the files.', 'Je parcours les fichiers.'],
  bash: ['Running a command.', 'Je lance une commande.'],
  edit: ['Making the changes.', "J'applique les changements."],
  web: ['Looking it up on the web.', 'Je cherche sur le web.'],
  agent: ['Bringing in a helper for this part.', "Je fais appel à de l'aide pour cette partie."],
  bots: ['Preparing the new bots.', 'Je prépare les nouveaux bots.'],
  brief: ['Briefing a teammate.', "Je briefe un coéquipier."],
  browser: ['Working in the browser.', 'Je travaille dans le navigateur.'],
  still: ['Still working on it.', 'Je travaille encore dessus.'],
  still2: ['Almost there, still going.', 'Ça avance, je continue.'],
  needs: ['I need your input on something.', "J'ai besoin de ton avis sur quelque chose."],
}
export const phrase = (k: keyof typeof P, lang: Lang) => P[k][lang === 'fr' ? 1 : 0]
export function ackPhrase(lang: Lang) { return phrase((['ack1', 'ack2', 'ack3'] as const)[Math.floor(Math.random() * 3)], lang) }
export function toolPhrase(tool: string | null | undefined, lang: Lang): string {
  const t = tool ?? ''
  const k: keyof typeof P =
    /^(Read|Grep|Glob|LS)$/.test(t) ? 'read'
    : t === 'Bash' ? 'bash'
    : /^(Edit|Write|MultiEdit|NotebookEdit)$/.test(t) ? 'edit'
    : /^Web(Search|Fetch)$/.test(t) ? 'web'
    : /^(Task|Agent)$/.test(t) ? 'agent'
    : /create_bot$/.test(t) ? 'bots'
    : /(start_bot|send_message)$/.test(t) ? 'brief'
    : /chrome/i.test(t) ? 'browser'
    : Math.random() < 0.5 ? 'still' : 'still2'
  return phrase(k, lang)
}
