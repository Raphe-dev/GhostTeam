// GhostTeam landing page: little bot characters, reveal-on-scroll, typed prompt, tabs, copy buttons, lightbox.
// Bot geometry mirrors ui/src/components/BotCharacter.vue.
(() => {
  const BODIES = {
    ghost: { head: 'M21 52 A29 29 0 0 1 79 52 V83 Q74.5 90 69 84 Q64 78 59.5 84 Q55 90 50 84 Q45 78 40.5 84 Q36 90 31 84 Q26 78 21 84 Z', top: 23, face: { x: 28, y: 40, w: 44, h: 26, r: 13 }, arms: [20.5, 79.5], armY: 58 },
    round: { head: 'M50 24 A32 32 0 1 1 49.99 24 Z', top: 24, face: { x: 28, y: 42, w: 44, h: 28, r: 13 }, arms: [18.5, 81.5], armY: 62 },
    boxy: { head: 'M33 26 H67 Q82 26 82 41 V71 Q82 86 67 86 H33 Q18 86 18 71 V41 Q18 26 33 26 Z', top: 26, face: { x: 26, y: 38, w: 48, h: 32, r: 10 }, arms: [17.5, 82.5], armY: 62 },
    tv: { head: 'M24 29 H76 Q87 29 87 40 V74 Q87 85 76 85 H24 Q13 85 13 74 V40 Q13 29 24 29 Z', top: 29, face: { x: 19, y: 36, w: 50, h: 42, r: 8 }, arms: [13.5, 86.5], armY: 64 },
  }
  const mix = (hex, other, t) => {
    const p = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16))
    const a = p(hex), b = p(other)
    return '#' + a.map((v, i) => Math.round(v * t + b[i] * (1 - t)).toString(16).padStart(2, '0')).join('')
  }
  let uid = 0

  function botSVG(el) {
    const body = BODIES[el.dataset.body] || BODIES.ghost
    const c = el.dataset.color || '#c678dd'
    const acc = el.dataset.acc || 'antenna'
    const mood = el.dataset.mood || 'idle'
    const id = 'b' + uid++
    const light = mix(c, '#ffffff', .55), dark = mix(c, '#000000', .7), eye = mix(c, '#ffffff', .35)
    const f = body.face
    const ey = f.y + f.h * .46, ex = [f.x + f.w * .31, f.x + f.w * .69], my = f.y + f.h * .8
    const t = body.top

    let accSvg = ''
    if (acc === 'antenna') accSvg = `<line x1="50" y1="${t}" x2="50" y2="${t - 9}" stroke="${dark}" stroke-width="2.4" stroke-linecap="round"/><circle cx="50" cy="${t - 11}" r="4" fill="${light}"/>`
    if (acc === 'sprout') accSvg = `<path d="M50 ${t + 1} V${t - 7}" stroke="#7fb85a" stroke-width="2.4" stroke-linecap="round"/><path d="M50 ${t - 6} C44 ${t - 14} 36 ${t - 10} 37 ${t - 6} C42 ${t - 3} 47 ${t - 4} 50 ${t - 6}Z" fill="#98c379"/><path d="M50 ${t - 7} C56 ${t - 15} 64 ${t - 11} 63 ${t - 7} C58 ${t - 4} 53 ${t - 5} 50 ${t - 7}Z" fill="#b3dc8f"/>`
    if (acc === 'ears') accSvg = `<path d="M30 ${t + 10} L27 ${t - 6} L42 ${t + 3} Z" fill="${c}"/><path d="M70 ${t + 10} L73 ${t - 6} L58 ${t + 3} Z" fill="${c}"/>`

    let eyes
    if (mood === 'sleep') {
      eyes = ex.map(x => `<path d="M${x - 5} ${ey + 1} Q${x} ${ey + 4} ${x + 5} ${ey + 1}" fill="none" stroke="${eye}" stroke-width="2.6" stroke-linecap="round"/>`).join('')
    } else {
      eyes = ex.map(x => `<g class="lid"><rect x="${x - 4.2}" y="${ey - 5.5}" width="8.4" height="11" rx="4.2" fill="${eye}"/><circle cx="${x + 1.4}" cy="${ey - 2.4}" r="1.6" fill="#fff" opacity=".9"/></g>`).join('')
    }
    const glasses = acc === 'glasses'
      ? ex.map(x => `<circle cx="${x}" cy="${ey}" r="8.5" fill="none" stroke="${light}" stroke-width="2"/>`).join('') + `<path d="M${ex[0] + 8.5} ${ey} H${ex[1] - 8.5}" stroke="${light}" stroke-width="2"/>`
      : ''
    const zzz = mood === 'sleep' ? `<text x="78" y="${t - 2}" font-size="11" font-weight="700" fill="${mix(c, '#ffffff', .5)}" font-family="system-ui">z</text><text x="86" y="${t - 10}" font-size="8" font-weight="700" fill="${mix(c, '#ffffff', .5)}" opacity=".7" font-family="system-ui">z</text>` : ''

    el.innerHTML = `<svg viewBox="0 0 100 100" aria-hidden="true">
      <defs>
        <linearGradient id="${id}g" x1="0" y1="0" x2=".3" y2="1"><stop offset="0" stop-color="${light}"/><stop offset=".55" stop-color="${c}"/><stop offset="1" stop-color="${dark}"/></linearGradient>
        <radialGradient id="${id}s"><stop offset="0" stop-color="#000" stop-opacity=".45"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
      </defs>
      <ellipse cx="50" cy="96" rx="24" ry="3.5" fill="url(#${id}s)"/>
      <ellipse cx="${body.arms[0]}" cy="${body.armY}" rx="5" ry="8" fill="${dark}"/>
      <ellipse cx="${body.arms[1]}" cy="${body.armY}" rx="5" ry="8" fill="${dark}"/>
      ${accSvg}
      <path d="${body.head}" fill="url(#${id}g)"/>
      <ellipse cx="38" cy="${t + 9}" rx="7" ry="4" fill="#fff" opacity=".28" transform="rotate(-25 38 ${t + 9})"/>
      <rect x="${f.x}" y="${f.y}" width="${f.w}" height="${f.h}" rx="${f.r}" fill="#1c1f26"/>
      <g class="eyes">${eyes}${glasses}</g>
      <circle cx="${ex[0] - 6}" cy="${my - 3}" r="2.6" fill="#e06c75" opacity=".35"/>
      <circle cx="${ex[1] + 6}" cy="${my - 3}" r="2.6" fill="#e06c75" opacity=".35"/>
      <path d="M${50 - 4} ${my - 1} Q50 ${my + 2.5} ${50 + 4} ${my - 1}" fill="none" stroke="${eye}" stroke-width="2" stroke-linecap="round"/>
      ${zzz}
    </svg>`
  }
  const bots = [...document.querySelectorAll('.bot')]
  bots.forEach(botSVG)

  // Eyes follow the cursor (cheap: one rAF per move)
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches
  if (!reduce) {
    let px = 0, py = 0, raf = 0
    addEventListener('pointermove', e => {
      px = e.clientX; py = e.clientY
      if (raf) return
      raf = requestAnimationFrame(() => {
        raf = 0
        for (const b of bots) {
          if (b.dataset.mood === 'sleep') continue
          const r = b.getBoundingClientRect()
          if (r.bottom < 0 || r.top > innerHeight) continue
          const dx = px - (r.left + r.width / 2), dy = py - (r.top + r.height / 2)
          const d = Math.hypot(dx, dy) || 1, k = Math.min(1, d / 400)
          const g = b.querySelector('.eyes')
          if (g) g.style.transform = `translate(${(dx / d) * 2.6 * k}px, ${(dy / d) * 2 * k}px)`
        }
      })
    }, { passive: true })
  }

  // Reveal on scroll
  const io = new IntersectionObserver(entries => {
    for (const e of entries) if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target) }
  }, { rootMargin: '0px 0px -8% 0px', threshold: .08 })
  document.querySelectorAll('.reveal').forEach((el, i) => {
    const sib = el.parentElement ? [...el.parentElement.children].filter(c => c.classList.contains('reveal')).indexOf(el) : 0
    el.style.transitionDelay = Math.min(sib, 6) * 60 + 'ms'
    io.observe(el)
  })

  // Nav background once scrolled
  const nav = document.getElementById('nav')
  const onScroll = () => nav.classList.toggle('scrolled', scrollY > 10)
  addEventListener('scroll', onScroll, { passive: true }); onScroll()

  // Typed prompt
  const typed = document.querySelector('.typed')
  if (typed) {
    const lines = JSON.parse(typed.dataset.lines)
    if (reduce) typed.textContent = lines[0]
    else {
      let li = 0, ci = 0, del = false
      const tick = () => {
        const s = lines[li]
        if (!del) { ci++; typed.textContent = s.slice(0, ci); if (ci === s.length) { del = true; return setTimeout(tick, 2200) } }
        else { ci -= 2; typed.textContent = s.slice(0, Math.max(0, ci)); if (ci <= 0) { del = false; li = (li + 1) % lines.length; ci = 0; return setTimeout(tick, 400) } }
        setTimeout(tick, del ? 18 : 38 + Math.random() * 40)
      }
      tick()
    }
  }

  // Install tabs
  const tabs = document.querySelectorAll('[data-tab]')
  tabs.forEach(t => t.addEventListener('click', () => {
    tabs.forEach(x => x.setAttribute('aria-selected', String(x === t)))
    document.querySelectorAll('[data-panel]').forEach(p => { p.hidden = p.dataset.panel !== t.dataset.tab })
  }))

  // Copy buttons
  document.querySelectorAll('.copy').forEach(b => b.addEventListener('click', async () => {
    const text = b.dataset.copy || b.parentElement.querySelector('code').textContent
    try { await navigator.clipboard.writeText(text.trim()); b.textContent = 'Copied'; b.classList.add('done') }
    catch { b.textContent = 'Press ⌘C' }
    setTimeout(() => { b.textContent = 'Copy'; b.classList.remove('done') }, 1600)
  }))

  // Lightbox
  const lb = document.getElementById('lightbox'), lbImg = lb.querySelector('img')
  document.querySelectorAll('[data-zoom]').forEach(img => img.addEventListener('click', () => {
    lbImg.src = img.currentSrc || img.src; lbImg.alt = img.alt; lb.hidden = false
  }))
  const close = () => { lb.hidden = true }
  lb.addEventListener('click', close)
  addEventListener('keydown', e => { if (e.key === 'Escape') close() })
})()
