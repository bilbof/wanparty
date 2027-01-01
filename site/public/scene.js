// The two desks. Each runs its own copy of the game, and the only link between them is the messages on the cable.
import { W, H, text } from './voxel.js'
import { S, act, changed, games, on } from './state.js'
const $ = q => document.querySelector(q), still = matchMedia('(prefers-reduced-motion:reduce)').matches
const PINS = ['#ff4d6d', '#ff8a3d', '#ffd23f', '#4ade80', '#2dd4bf', '#38bdf8', '#818cf8', '#f472b6'], WHO = ['#ff4d6d', '#38bdf8']
const PORT = 'M12 8h76a6 6 0 0 1 6 6v51a3 3 0 0 1-3 3H76v9a3 3 0 0 1-3 3H62v9a3 3 0 0 1-3 3H41a3 3 0 0 1-3-3v-9H27a3 3 0 0 1-3-3v-9H9a3 3 0 0 1-3-3V14a6 6 0 0 1 6-6z'

// ---- where everything goes, on wide and narrow windows ----
const WIDE = { w: 1440, h: 560, A: [262, 0], B: [1178, 0], pA: [560, 346], pB: [880, 346], lead: ['M474 290 C500 290 480 346 508 346', 'M932 346 C960 346 940 290 966 290'], cable: 'M612 346 C730 346 815 300 800 205 C787 125 653 125 640 205 C625 300 710 346 828 346', dome: [1150, 500, 480], sun: [690, 70] }
const TALL = { w: 720, h: 1150, A: [262, 0], B: [458, 600], pA: [560, 346], pB: [160, 946], lead: ['M474 290 C500 290 480 346 508 346', 'M212 946 C240 946 220 890 246 890'], cable: 'M612 346 C730 346 720 510 560 530 C400 550 190 490 80 620 C0 720 10 946 108 946', dome: [420, 1060, 520], sun: [640, 60] }
const desk = (x, y, flip) => `<g transform="translate(${x} ${y})${flip ? ' scale(-1 1)' : ''}"><path d="M-205 414h20v92h-20zM330 414h20v92h-20z" fill="#5b2a14"/><path d="M-242 400h622v16h-622z" fill="#7a3b1d"/><path d="M-242 400h622v6h-622z" fill="#b5622f"/>
<path d="M-64 352h128l22 48h-172z" fill="#cbbf9f"/><path d="M-64 352h128l6 12h-140z" fill="#a89c7c"/><rect x="-212" y="34" width="424" height="322" rx="26" fill="#f2e8cf"/><path d="M-212 318h424v12a26 26 0 0 1-26 26h-372a26 26 0 0 1-26-26z" fill="#d6c9a6"/><rect x="-202" y="48" width="404" height="260" rx="16" fill="#1b1725"/><circle cx="184" cy="337" r="6" fill="#22c55e"/><path d="M-188 332h60v4h-60zM-188 340h60v4h-60z" fill="#bcae88"/></g>`
const extras = [(x, y) => `<g transform="translate(${x - 238} ${y})"><path d="M0 400v-44h-0z"/><path d="M-2 356h22v44H-2z" fill="#e11d48"/><path d="M-2 364q-14 0-14 12t14 12" fill="none" stroke="#e11d48" stroke-width="5"/></g>`, (x, y) => `<g transform="translate(${x + 226} ${y})"><path d="M-14 400l-6-34h34l-6 34z" fill="#d97745"/><path d="M-3 368q-28-24-20-58 20 20 20 58 0-46 22-66 8 40-22 66z" fill="#3f9d62"/></g>`]

const here = Intl.DateTimeFormat().resolvedOptions().timeZone || 'Europe/London', hour = tz => +new Intl.DateTimeFormat('en-GB', { timeZone: tz, hour: 'numeric', hourCycle: 'h23' }).format()
const clock = tz => new Intl.DateTimeFormat([], { timeZone: tz, hour: 'numeric', minute: '2-digit' }).format(), city = tz => tz === 'America/Los_Angeles' ? 'San Francisco' : tz.split('/').pop().replace(/_/g, ' '), dark = h => h < 6 || h >= 20
// Sam lives in a different city each visit, where it's dark when it's light where you are, or the other way round.
const night = dark(hour(here)), far = ['Europe/London', 'Europe/Paris', 'Europe/Berlin', 'Europe/Lisbon', 'America/New_York', 'America/Los_Angeles', 'America/Chicago', 'America/Sao_Paulo', 'America/Mexico_City', 'Asia/Tokyo', 'Asia/Seoul', 'Asia/Singapore', 'Asia/Kolkata', 'Asia/Dubai', 'Africa/Nairobi', 'Australia/Sydney', 'Pacific/Auckland', 'Pacific/Honolulu']
const away = far.filter(z => city(z) !== city(here) && dark(hour(z)) !== night), there = away[Math.random() * away.length | 0] ?? 'Asia/Tokyo'

let G, pts, len, cut, svg
function layout() {
  const L = innerWidth < 760 ? TALL : WIDE; if (L === G) return; G = L
  const flip = night, [dx, dy, dr] = L.dome, X = x => flip ? L.w - x : x, tall = L === TALL
  const stars = Array.from({ length: 22 }, (_, i) => { const a = Math.PI * (1 + ((i * .618) % 1)), r = dr * (.55 + ((i * .37) % 1) * .4); return `<circle cx="${X(dx + Math.cos(a) * r)}" cy="${dy + Math.sin(a) * r}" r="${1.5 + i % 3}" fill="#fff" class="star" style="animation-delay:${-i * .7}s"/>` }).join('')
  // On a narrow screen sam is below you, so the night can only be down there; otherwise it's on whichever side is dark.
  const moonA = tall && flip
  const s = $('#scene'); s.style.aspectRatio = `${L.w}/${L.h}`; svg = $('#sky'); svg.setAttribute('viewBox', `0 0 ${L.w} ${L.h}`)
  const sky = tall ? (moonA ? `<path d="M0 0H720V500Q360 600 0 500z" fill="url(#night)"/><path d="M640 36a40 40 0 1 0 34 58 32 32 0 0 1-34-58z" fill="#ffe9a8"/>` : `<circle cx="${dx}" cy="${dy}" r="${dr}" fill="url(#night)"/>${stars}<path d="M640 600a34 34 0 1 0 30 50 28 28 0 0 1-30-50z" fill="#ffe9a8"/>`) : `<circle cx="${X(dx)}" cy="${dy}" r="${dr}" fill="url(#night)"/>${stars}<g transform="translate(${flip ? 480 : 850} 52)"><path d="M30 0a34 34 0 1 0 30 50 28 28 0 0 1-30-50z" fill="#ffe9a8" ${flip ? '' : 'transform="translate(40 10)"'}/></g><circle cx="${X(545)}" cy="84" r="38" fill="#fff3c4" class="sun"/>`
  svg.innerHTML = `<defs><linearGradient id="night" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a2150"/><stop offset="1" stop-color="#4b3a86"/></linearGradient></defs>${sky}
${tall ? `<path d="M-400 1160V1096Q360 1060 1120 1096V1160z" fill="#1b1725"/><path d="M20 506h620v8H20z" fill="#1b1725" opacity=".25"/>` : `<path d="M-2000 570V505L-20 500Q720 470 1460 500L3440 505V570z" fill="#1b1725"/>`}
${[L.lead[0], L.cable, L.lead[1]].map(d => `<path d="${d}" fill="none" stroke="#1b1725" stroke-width="17" stroke-linecap="round"/><path d="${d}" fill="none" stroke="#2f7fd1" stroke-width="10" stroke-linecap="round"/><path d="${d}" fill="none" stroke="#7fb5ee" stroke-width="2.5" stroke-linecap="round" transform="translate(0 -2)"/>`).join('')}
${desk(...L.A)}${desk(...L.B, true)}${extras[0](...L.A)}${extras[1](...L.B)}<g id="dots"></g>`
  const put = (q, x, y, w, h) => Object.assign($(q).style, { left: x / L.w * 100 + '%', top: y / L.h * 100 + '%', width: w / L.w * 100 + '%', ...(h ? { height: h / L.h * 100 + '%' } : {}) })
  put('#screenA', L.A[0] - 192, L.A[1] + 58, 384, 240); put('#screenB', L.B[0] - 192, L.B[1] + 58, 384, 240)
  put('#plugA', L.pA[0] - 54, L.pA[1] - 54, 108); put('#plugB', L.pB[0] - 54, L.pB[1] - 54, 108); put('#whoA', L.A[0] - 212, L.A[1] - 4, 424); put('#whoB', L.B[0] - 212, L.B[1] - 4, 424)
  // One list of points for the whole trip, so moving a packet is only a lookup.
  const one = document.createElementNS('http://www.w3.org/2000/svg', 'path'), P = [L.lead[0], L.cable, L.lead[1]].map(d => { one.setAttribute('d', d); const n = one.getTotalLength(), out = []; for (let i = 0; i <= n; i += 4) { const p = one.getPointAtLength(i); out.push([p.x, p.y]) } return out })
  pts = P.flat(); len = pts.length; cut = [P[0].length / len, (P[0].length + P[1].length) / len]; dots = []; packets.length = 0
}

// ---- the cable ----
let dots = [], sims = [], last = [0, 0]
const packets = [], TRIP = 1150, LATE = 1700
export const meters = { sent: 0, got: 0 }
const gate = i => i ? S.samOpen : S.open
function send(from, msg, label) {
  const size = JSON.stringify(msg).length
  if (!label) { const n = Math.min(size, 900) + 40; if (gate(from) && !from) { S.sent += n; meters.sent += n } }
  packets.push({ from, msg, label, t: performance.now(), size, seen: 0 })
}
const pulse = (i, ok) => { const r = $(i ? '#plugB' : '#plugA').querySelectorAll('rect'), q = r[Math.random() * r.length | 0]; if (!still) q?.animate([{ opacity: 1, fill: ok ? '#fff' : '#ff2b50' }, { opacity: .55 }], 260) }
function deliver(now) {
  let n = 0
  for (const p of packets) {
    const q = Math.min(1, (now - p.t) / TRIP), f = p.from ? 1 - q : q
    if (p.stop) { const b = (now - p.stop) / 520; if (b > 1) p.end = true; else dot(n++, p.at - (p.from ? -1 : 1) * b * .05, p, 1 - b, b * b * 46); continue }
    // Checked twice, like the real thing: by your computer on the way out, and by theirs on the way in.
    for (const k of [0, 1]) { const who = k ? 1 - p.from : p.from, past = p.from ? f <= cut[1 - k] : f >= cut[k]; if (p.seen === k && past) { p.seen++; const ok = gate(who) && !(p.label && k); pulse(who, ok); if (!ok) { p.stop = now; p.at = f; if (!who) S.blocked++; break } } }
    if (p.stop) continue
    if (q >= 1) { p.end = true; if (!p.label) { last[1 - p.from] = now; if (p.from) { const b = Math.min(p.size, 900) + 40; S.got += b; meters.got += b } sims[1 - p.from]?.got(p.msg) } continue }
    dot(n++, f, p, 1, 0)
  }
  for (let i = packets.length - 1; i >= 0; i--) if (packets[i].end) packets.splice(i, 1)
  for (; n < dots.length; n++) dots[n].style.display = 'none'
}
function dot(n, f, p, a, drop) {
  let e = dots[n]; if (!e) { e = document.createElementNS('http://www.w3.org/2000/svg', 'g'); e.innerHTML = '<circle stroke="#1b1725" stroke-width="2.5"/><text text-anchor="middle" y="-18" font-size="17" font-weight="700"/>'; $('#dots').append(e); dots.push(e) }
  const [x, y] = pts[Math.max(0, Math.min(len - 1, f * len | 0))], c = e.firstChild, t = e.lastChild
  e.style.display = ''; e.setAttribute('transform', `translate(${x} ${y + drop})`); e.setAttribute('opacity', a); c.setAttribute('r', p.label ? 10 : p.msg.k === 'at' ? 5 : 8.5); c.setAttribute('fill', p.stop ? '#ff2b50' : p.label ? '#1b1725' : WHO[p.from])
  t.textContent = p.label ? p.stop ? p.label + ': blocked' : p.label : ''; t.setAttribute('fill', G === WIDE ? '#1b1725' : '#fff'); t.setAttribute('stroke', G === WIDE ? '#ffc82c' : '#1b1725'); t.setAttribute('paint-order', 'stroke'); t.setAttribute('stroke-width', 5)
}

// ---- running the games ----
export const run = { paused: still }
const screens = ['#screenA', '#screenB'].map($), ctxs = screens.map(c => c.getContext('2d'))
let playing, seen = new Set([1]), then = 0, open = true, junk = 4000
function start(g) { playing = g; packets.length = 0; last = [performance.now(), performance.now()]; sims = [0, 1].map(i => new g(i, m => send(i, m), ctxs[i])); if (run.paused) warm(); if (!still) screens.forEach(s => s.animate([{ filter: 'brightness(4) contrast(.4)', transform: 'scaleY(.02)' }, { filter: 'brightness(1.6)', transform: 'scaleY(1)' }, { filter: 'none' }], 380)) }
function warm() { for (let i = 0; i < 150; i++) for (const s of [0, 1]) { sims[s].tick(1 / 30); for (const p of packets.splice(0)) sims[1 - p.from].got(p.msg) } for (const s of sims) s.ouch = s.flash = 0; paint(.03) }
function paint(dt) {
  const now = performance.now()
  sims.forEach((s, i) => { s.draw(dt); if (now - last[i] > LATE && !run.paused) { const c = ctxs[i]; c.fillStyle = '#1b1725b0'; c.fillRect(0, 42, W, 15); text(c, `waiting for ${i ? S.me : 'sam'}` + '.'.repeat(now / 400 % 4 | 0), W / 2, 47, '#fff', 1, null, true) } })
  for (const c of mirrors) c.drawImage(screens[0], 0, 0)
}
const mirrors = new Set()
/** Show the left screen somewhere else as well, and let it be played there. */
export function mirror(c) { mirrors.add(c.getContext('2d')); control(c, 0); watch(c) }
const eyes = new IntersectionObserver(es => { for (const e of es) e.isIntersecting ? seen.add(e.target) : seen.delete(e.target); seen.delete(1) }, { rootMargin: '80px' })
export const watch = e => eyes.observe(e)
function frame(now) {
  requestAnimationFrame(frame)
  if (now - then < 30 || document.hidden || !seen.size) return
  const dt = Math.min(.06, (now - then) / 1000); then = now
  if (run.paused) return
  const o = gate(0) && gate(1); if (o && !open) send(0, sims[0].sync()); open = o
  for (const s of sims) s.tick(dt)
  if ((junk -= dt * 1000) < 0) { junk = 7000 + Math.random() * 6000; if (S.party?.people.includes('sam')) send(1, { k: 'x' }, ['file sharing', 'screen sharing', 'port scan', 'remote login'][Math.random() * 4 | 0]) }
  deliver(performance.now()); paint(dt)
}
function control(c, i) {
  const at = e => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) / r.width * W, (e.clientY - r.top) / r.height * H] }
  const go = (e, alt) => { if (run.paused) pause(false); sims[i].click(...at(e), alt) }
  c.addEventListener('click', e => go(e)); c.addEventListener('contextmenu', e => { e.preventDefault(); go(e, true) })
  c.addEventListener('pointermove', e => sims[i].steer(at(e)[0] / W * 2 - 1)); c.addEventListener('pointerleave', () => sims[i].steer(0))
  const K = { ArrowUp: 'u', w: 'u', ArrowDown: 'd', s: 'd', ArrowLeft: 'l', a: 'l', ArrowRight: 'r', d: 'r', ' ': 'act', Enter: 'act' }
  for (const t of ['keydown', 'keyup']) c.addEventListener(t, e => { const k = K[e.key.length === 1 ? e.key.toLowerCase() : e.key]; if (!k || e.metaKey || e.ctrlKey) return; e.preventDefault(); if (run.paused) pause(false); sims[i].key(k, t === 'keydown') })
  c.addEventListener('blur', () => 'udlr'.split('').forEach(k => { if (sims[i].keys) sims[i].keys[k] = false }))
}
function pause(p) { run.paused = p; last = [performance.now(), performance.now()]; packets.length = 0; $('#pause').textContent = p ? 'Play' : 'Pause'; changed() }

layout(); addEventListener('resize', layout)
for (const q of ['#plugA', '#plugB']) $(q).querySelector('svg').outerHTML = `<svg viewBox="0 0 100 100" aria-hidden="true"><path d="${PORT}" fill="#1b1725"/>${PINS.map((c, i) => `<rect x="${14.4 + i * 9.43}" y="8" width="5.6" height="30" rx="1.5" fill="${c}" opacity=".55"/>`).join('')}</svg>`
$('#games').innerHTML = games.map((g, i) => `<button data-i="${i}">${g.title}</button>`).join('')
$('#games').onclick = e => { const b = e.target.closest('button'); if (b) act.play(games[b.dataset.i]) }
$('#pause').onclick = () => pause(!run.paused); pause(run.paused)
$('#plugA').onclick = () => { if (!S.inside) act.join('friday'); else act.allow(!S.open) }
$('#plugB').onclick = () => act.sam(!S.samOpen)
screens.forEach(control); watch($('#scene'))
const who = () => { $('#whoA').textContent = `You, ${city(here)}, ${clock(here)}`; $('#whoB').textContent = `sam, ${city(there)}, ${clock(there)}` }; who(); setInterval(who, 20000)
on(() => {
  if (S.game !== playing) start(S.game)
  for (const [q, ok, w] of [['#plugA', S.open, 'your'], ['#plugB', S.samOpen, "sam's"]]) { const b = $(q); b.setAttribute('aria-pressed', ok); b.setAttribute('aria-label', `${S.game.title} is ${ok ? 'allowed' : 'blocked'} on ${w} computer. Click to change.`); b.querySelector('span').textContent = ok ? 'Allowed' : q === '#plugA' && !S.inside ? 'Not in a party' : 'Blocked' }
  document.querySelectorAll('#games button').forEach(b => b.setAttribute('aria-pressed', games[b.dataset.i] === S.game))
})
$('#scene').classList.add('on') // hidden until now, so nobody sees the pieces before they're in place
requestAnimationFrame(frame)
