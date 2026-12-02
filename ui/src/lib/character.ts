// Little bot co-workers: looks, moods and a shared pointer tracker so their eyes can follow you.
import { reactive } from 'vue'

export type Body = 'round' | 'boxy' | 'capsule' | 'cloud' | 'dome' | 'ghost' | 'hex' | 'tv' | 'bean' | 'egg'
export type Eyes = 'dots' | 'oval' | 'pixel' | 'visor' | 'line' | 'flat' | 'sleepy' | 'big' | 'heart' | 'star'
export type Accessory = 'antenna' | 'twin' | 'ears' | 'sprout' | 'headset' | 'glasses' | 'none'
export interface Look { body: Body; eyes: Eyes; accessory: Accessory }
export type Mood = 'idle' | 'think' | 'work' | 'alert' | 'happy' | 'sleep' | 'wake'

export const BODIES: Body[] = ['round', 'boxy', 'capsule', 'cloud', 'dome', 'ghost', 'hex', 'tv', 'bean', 'egg']
/** The order shown in the bot editor: the ghost first (BODIES' order stays fixed, it seeds default looks). */
export const BODY_PICKER: Body[] = ['ghost', ...BODIES.filter(b => b !== 'ghost')]
export const EYES: Eyes[] = ['dots', 'oval', 'pixel', 'visor', 'line', 'flat', 'sleepy', 'big', 'heart', 'star']
export const ACCESSORIES: Accessory[] = ['antenna', 'twin', 'ears', 'sprout', 'headset', 'glasses', 'none']
export const MOODS: { id: Mood; label: string; icon: string }[] = [
  { id: 'idle', label: 'Idle', icon: '🙂' },
  { id: 'think', label: 'Thinking', icon: '💭' },
  { id: 'work', label: 'Working', icon: '⌨️' },
  { id: 'alert', label: 'Needs you', icon: '✋' },
  { id: 'happy', label: 'Done!', icon: '🎉' },
  { id: 'sleep', label: 'Offline', icon: '💤' },
]
// One Dark-friendly body colours
export const BOT_COLORS = ['#C678DD', '#61AFEF', '#56B6C2', '#98C379', '#E5C07B', '#D19A66', '#E06C75', '#9DA5B4']

function hash(s: string) {
  let h = 2166136261
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619)
  return h >>> 0
}

/** Every bot gets a stable look even before one is chosen. */
export function defaultLook(seed: string): Look {
  const h = hash(seed || 'bot')
  return { body: BODIES[h % BODIES.length], eyes: EYES[(h >> 5) % EYES.length], accessory: ACCESSORIES[(h >> 10) % (ACCESSORIES.length - 1)] }
}

export function normalizeLook(l: any, seed: string): Look {
  const d = defaultLook(seed)
  return {
    // 'blob' was replaced by 'cloud' (it looked like a bigger 'round')
    body: l?.body === 'blob' ? 'cloud' : BODIES.includes(l?.body) ? l.body : d.body,
    eyes: EYES.includes(l?.eyes) ? l.eyes : d.eyes,
    accessory: ACCESSORIES.includes(l?.accessory) ? l.accessory : d.accessory,
  }
}

export function randomLook(): Look {
  const r = <T,>(a: T[]) => a[Math.floor(Math.random() * a.length)]
  return { body: r(BODIES), eyes: r(EYES), accessory: r(ACCESSORIES) }
}

export function moodFor(status: string | undefined, tool?: string | null, celebrating?: boolean): Mood {
  if (celebrating) return 'happy'
  switch (status) {
    case 'working': return tool ? 'work' : 'think'
    case 'needs_you': return 'alert'
    case 'starting': return 'wake'
    case 'idle': return 'idle'
    default: return 'sleep'
  }
}

// One window listener shared by every character.
export const pointer = reactive({ x: -9999, y: -9999, t: 0 })
let installed = false
export function trackPointer() {
  if (installed || typeof window === 'undefined') return
  installed = true
  let raf = 0
  window.addEventListener('mousemove', e => {
    if (raf) return
    raf = requestAnimationFrame(() => { raf = 0; pointer.x = e.clientX; pointer.y = e.clientY; pointer.t = performance.now() })
  }, { passive: true })
}
