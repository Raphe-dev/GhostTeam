// The little chat bubble that names a bot when you hover it in the collapsed sidebar.
import { reactive } from 'vue'

export const tip = reactive({ show: false, text: '', sub: '', color: '', x: 0, y: 0 })

export function showTip(el: Element, text: string, sub = '', color = '') {
  const r = el.getBoundingClientRect()
  Object.assign(tip, { show: true, text, sub, color, x: r.right + 8, y: r.top + r.height / 2 })
}
export function hideTip() { tip.show = false }
