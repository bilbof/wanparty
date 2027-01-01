import { W, H, noise, text } from './voxel.js'
const COL = ['#ff4d6d', '#38bdf8'], rnd = n => Math.random() * n

class Flat {
  constructor(me, send, ctx) { this.me = me; this.send = send; this.ctx = ctx; this.t = 0; this.mine = 0; this.at = .1; this.cur = [0, 1].map(i => ({ x: 30 + i * 90, y: 50, gx: 30 + i * 90, gy: 50 })) }
  get a() { return this.cur[this.me] }
  hold() { this.mine = 6 }
  steer() {}
  key(k, on) { this.hold(); if (!on) return; const a = this.a; a.gx = Math.max(2, Math.min(W - 3, a.gx + (k === 'r' ? 10 : k === 'l' ? -10 : 0))); a.gy = Math.max(2, Math.min(H - 3, a.gy + (k === 'd' ? 10 : k === 'u' ? -10 : 0))); if (k === 'act') this.click(a.gx, a.gy) }
  say(m) { this.hear(m, this.me); this.send(m) }
  got(m) { if (m.k === 'at') { const c = this.cur[1 - this.me]; c.gx = m.x; c.gy = m.y } else this.hear(m, 1 - this.me) }
  tick(dt) {
    this.t += dt; this.mine -= dt
    for (const c of this.cur) { const dx = c.gx - c.x, dy = c.gy - c.y, d = Math.hypot(dx, dy), s = Math.min(d, this.speed * dt); c.going = d > 1; if (d > .01) { c.x += dx / d * s; c.y += dy / d * s; c.left = dx < 0 } }
    if ((this.at -= dt) < 0) { this.at = .25; this.send({ k: 'at', x: Math.round(this.a.gx), y: Math.round(this.a.gy) }) }
  }
}

// ---- paint party ----
const PIC = [
  [{ r: '#ff4d6d', w: '#ffd1da' }, ['..rrrr....rrrr..', '.rrrrrr..rrrrrr.', 'rrwwrrrrrrrrrrrr', 'rrwrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrr', 'rrrrrrrrrrrrrrrr', '.rrrrrrrrrrrrrr.', '..rrrrrrrrrrrr..', '...rrrrrrrrrr...', '....rrrrrrrr....', '.....rrrrrr.....', '......rrrr......', '.......rr.......']],
  [{ k: '#8b7fb0', 1: '#ff4d6d', 2: '#ff8a3d', 3: '#ffd23f', 4: '#4ade80', 5: '#2dd4bf', 6: '#38bdf8', 7: '#818cf8', 8: '#f472b6' }, ['kkkkkkkkkkkkkkkkkk', 'k1k2k3k4k5k6k7k8kk', 'k1k2k3k4k5k6k7k8kk', 'k1k2k3k4k5k6k7k8kk', 'k1k2k3k4k5k6k7k8kk', 'kkkkkkkkkkkkkkkkkk', 'kkkkkkkkkkkkkkkkkk', 'kkkkkkkkkkkkkkkkkk', '...kkkkkkkkkkkk...', '...kkkkkkkkkkkk...', '.....kkkkkkkk.....', '.....kkkkkkkk.....']],
  [{ y: '#ffd23f', o: '#ff8a3d', r: '#e11d48', g: '#4ade80', w: '#fff3c4' }, ['oooooooooooooooo', 'owwwwwwwwwwwwwwo', '.oyyyyyyyyyyyyo.', '.oyyrryyyyyyyyo.', '..oyrryyygyyyo..', '..oyyyyyyyrryo..', '...oyygyyyrro...', '...oyyyyyyyyo...', '....oyyrryyo....', '....oyyrryyo....', '.....oyyyyo.....', '.....oygyyo.....', '......oyyo......', '.......oo.......']],
]
const PAINT = ['#ffd23f', '#4ade80', '#f472b6', '#fffdf6', '#818cf8']
export class Paint extends Flat {
  static title = 'Paint Party'; static app = 'paintparty'; static port = 'UDP 47800'
  speed = 150
  constructor(...a) { super(...a); this.fresh(0); this.done = 0; this.bits = []; this.todo.slice(0, 70).forEach(([i, c]) => this.cell[i] = c) }
  fresh(n) { const [c, rows] = PIC[this.n = n], ox = (32 - rows[0].length) >> 1, oy = (20 - rows.length) >> 1; this.cell = Array(640).fill(null); this.todo = []; rows.forEach((r, y) => [...r].forEach((k, x) => c[k] && this.todo.push([(y + oy) * 32 + x + ox, c[k]]))); this.todo.sort((p, q) => (p[0] / 32 | 0) + noise(p[0]) * 3 - (q[0] / 32 | 0) - noise(q[0]) * 3) }
  tick(dt) {
    super.tick(dt); const a = this.a, free = this.todo.filter(([i, c]) => !this.cell[i] && ((i % 32) < 16) === !this.me)
    if (this.mine < 0) { if (free.length) { const [i, c] = this.aim && !this.cell[this.aim[0]] ? this.aim : this.aim = free.slice(0, 14).sort((p, q) => this.far(p[0]) - this.far(q[0]))[0]; a.gx = i % 32 * 5 + 2; a.gy = (i / 32 | 0) * 5 + 2; if (this.far(i) < 2.5) this.say({ k: 'dab', i, c }) } else { a.gx = 80 + Math.cos(this.t * 2 + this.me * 3) * 62; a.gy = 50 + Math.sin(this.t * 2 + this.me * 3) * 40 } }
    if (this.me === 0) { if (this.todo.every(([i]) => this.cell[i])) { if (!this.done) this.say({ k: 'yay' }); if ((this.done += dt) > 4) { this.done = 0; this.say({ k: 'new', n: (this.n + 1) % PIC.length }) } } }
    for (const b of this.bits) { b.vy += dt * 90; b.x += b.vx * dt; b.y += b.vy * dt } this.bits = this.bits.filter(b => b.y < 110)
  }
  far(i) { return Math.hypot(i % 32 * 5 + 2 - this.a.x, (i / 32 | 0) * 5 + 2 - this.a.y) }
  click(x, y) { this.hold(); const a = this.a; a.x = a.gx = x; a.y = a.gy = y; this.hue = ((this.hue ?? -1) + 1) % PAINT.length; for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [-1, 0], [0, -1]]) { const X = (x / 5 | 0) + dx, Y = (y / 5 | 0) + dy; if (X >= 0 && Y >= 0 && X < 32 && Y < 20) this.say({ k: 'dab', i: Y * 32 + X, c: PAINT[this.hue] }) } }
  hear(m) { if (m.k === 'dab') this.cell[m.i] = m.c; if (m.k === 'new') this.fresh(m.n); if (m.k === 'yay') for (let i = 0; i < 70; i++) this.bits.push({ x: 80, y: 55, vx: rnd(160) - 80, vy: -rnd(110) - 10, c: ['#ff4d6d', '#ffd23f', '#4ade80', '#38bdf8', '#f472b6'][i % 5] }); if (m.k === 'all') { this.fresh(m.n); this.cell = m.c } }
  sync() { return { k: 'all', n: this.n, c: this.cell } }
  draw() {
    const c = this.ctx; c.fillStyle = '#1b1725'; c.fillRect(0, 0, W, H)
    for (let i = 0; i < 640; i++) { c.fillStyle = this.cell[i] ?? '#272134'; c.fillRect(i % 32 * 5, (i / 32 | 0) * 5, 4, 4) }
    c.fillStyle = '#3d3552'; for (const [i] of this.todo) if (!this.cell[i]) c.fillRect(i % 32 * 5, (i / 32 | 0) * 5, 4, 4)
    for (const b of this.bits) { c.fillStyle = b.c; c.fillRect(b.x | 0, b.y | 0, 3, 3) }
    this.cur.forEach((p, i) => { const x = Math.round(p.x), y = Math.round(p.y); c.fillStyle = '#fff'; c.fillRect(x - 1, y - 1, 7, 7); c.fillStyle = COL[i]; c.fillRect(x, y, 5, 5); text(c, i === this.me ? 'you' : this.me ? 'alex' : 'sam', x + 8, y + 1, '#fff') })
  }
}

// ---- factory: two engineers and a conveyor belt ----
const G = 10, belt = []
for (let x = 3; x <= 12; x++) belt.push([x, 1]); for (let y = 2; y <= 8; y++) belt.push([12, y]); for (let x = 11; x >= 4; x--) belt.push([x, 8])
const PLAN = [['drill', 0, 0, 3], ...belt.slice(0, 7).map(b => ['belt', ...b, 1]), ['oven', 5, 2, 2], ...belt.slice(7, 12).map(b => ['belt', ...b, 1]), ['sun', 14, 0, 2], ['make', 8, 3, 3], ...belt.slice(12, 18).map(b => ['belt', ...b, 1]), ['sun', 14, 3, 2], ...belt.slice(18).map(b => ['belt', ...b, 1]), ['make', 5, 5, 3], ['sun', 14, 6, 2], ['silo', 1, 6, 3]]
export class Factory extends Flat {
  static title = 'Factory'; static app = 'factory'; static port = 'UDP 34197'
  speed = 42
  constructor(...a) { super(...a); this.reset(); for (let i = 0; i < 16; i++) this.built[i] = 1; this.smoke = []; this.wait = 0 }
  reset() { this.built = PLAN.map(() => 0); this.extra = []; this.items = []; this.made = 0; this.rocket = 0; this.next = 0 }
  tick(dt) {
    super.tick(dt); const a = this.a, mine = PLAN.map((p, i) => i).filter(i => !this.built[i]), i = mine.find(i => i % 2 === this.me) ?? mine[0]
    if (this.mine < 0) { if (i !== undefined) { const [, x, y, s] = PLAN[i]; a.gx = (x + s / 2) * G + (this.me ? 7 : -7); a.gy = (y + s) * G - 2; this.wait -= dt; if (Math.hypot(a.gx - a.x, a.gy - a.y) < 4 && this.wait < 0) { this.wait = .28; this.say({ k: 'put', i }) } } else if (!a.going) { a.gx = this.rocket ? 60 + this.me * 14 : 20 + rnd(120); a.gy = this.rocket ? 60 : 15 + rnd(75) } }
    let n = 0; belt.forEach((b, j) => { if (n === j && this.built[PLAN.findIndex(p => p[0] === 'belt' && p[1] === b[0] && p[2] === b[1])]) n++ })
    if ((this.next -= dt) < 0) { this.next = .42; this.items.push({ p: 0 }) }
    this.items.sort((p, q) => q.p - p.p).forEach((it, k) => { const stop = k ? this.items[k - 1].p - .55 : n - .4; it.p = Math.min(it.p + dt * 2.6, Math.max(it.p, stop)) })
    if (n === belt.length && this.built[PLAN.length - 1]) { const e = this.items[0]; if (e && e.p > belt.length - .6) { this.items.shift(); this.made++ } }
    if (this.me === 0 && this.made >= 32 && !this.rocket) this.say({ k: 'launch' })
    if (this.rocket) { this.rocket += dt; if (this.me === 0 && this.rocket > 5.5) this.say({ k: 'new' }) }
    if (Math.random() < dt * 9) for (const [j, p] of PLAN.entries()) if (this.built[j] && (p[0] === 'oven' || p[0] === 'make') && Math.random() < .4) this.smoke.push({ x: p[1] * G + p[3] * 5 + rnd(4), y: p[2] * G + 2, t: 0 })
    for (const s of this.smoke) { s.t += dt; s.y -= dt * 9; s.x += dt * 4 } this.smoke = this.smoke.filter(s => s.t < 1.6)
  }
  click(x, y) { this.hold(); this.a.gx = x; this.a.gy = y; this.say({ k: 'lamp', x: x / G | 0, y: y / G | 0 }) }
  hear(m) { if (m.k === 'put') this.built[m.i] = 1; if (m.k === 'lamp') { const i = this.extra.findIndex(e => e[0] === m.x && e[1] === m.y); if (i < 0) this.extra.push([m.x, m.y]); else this.extra.splice(i, 1) } if (m.k === 'launch') this.rocket = .01; if (m.k === 'new') this.reset(); if (m.k === 'all') { this.reset(); this.built = m.b; this.extra = m.e; this.made = m.m } }
  sync() { return { k: 'all', b: this.built, e: this.extra, m: this.made } }
  draw() {
    const c = this.ctx, R = (f, x, y, w, h) => { c.fillStyle = f; c.fillRect(x, y, w, h) }, go = this.t * 26 % 5
    if (!Factory.ground) { Factory.ground = []; for (let y = 0; y < 50; y++) for (let x = 0; x < 80; x++) { const n = noise(x >> 2, y >> 2) * .6 + noise(x, y) * .4, ore = Math.hypot(x - 7, y - 7) < 9 + noise(x, y) * 3, cu = Math.hypot(x - 40, y - 45) < 7 + noise(y, x) * 3; Factory.ground.push(ore && noise(x, y, 3) > .45 ? '#5f7d92' : cu && noise(x, y, 4) > .45 ? '#b06a3e' : n > .62 ? '#6a5138' : n > .36 ? '#5f4831' : '#54402b') } }
    Factory.ground.forEach((f, i) => R(f, i % 80 * 2, (i / 80 | 0) * 2, 2, 2))
    PLAN.forEach(([k, x, y], i) => { if (this.built[i] && k === 'belt') {
      const j = belt.findIndex(b => b[0] === x && b[1] === y), n = belt[j + 1] ?? [x - 1, y], dx = n[0] - x, dy = n[1] - y; x *= G; y *= G
      R('#2c2c30', x, y, G, G); R('#8d8a80', x, y, dx ? G : 1, dx ? 1 : G); R('#8d8a80', dx ? x : x + 9, dx ? y + 9 : y, dx ? G : 1, dx ? 1 : G); c.fillStyle = '#d9b13b'
      for (const o of [go, go + 5]) for (let q = -2; q <= 2; q++) { const h = (o - Math.abs(q) + 10) % 10 | 0; if (dx) c.fillRect(dx > 0 ? x + h : x + 9 - h, y + 5 + q, 1, 1); else c.fillRect(x + 5 + q, y + h, 1, 1) } } })
    for (const it of this.items) { const j = it.p | 0, b = belt[j], n = belt[j + 1] ?? [b[0] - 1, b[1]], f = it.p - j, x = (b[0] + (n[0] - b[0]) * f) * G + 3, y = (b[1] + (n[1] - b[1]) * f) * G + 3, col = j < 4 ? '#7fa3bb' : j < 15 ? '#e4e7ea' : j < 20 ? '#4ade80' : '#ff5a5a'; R('#0005', x, y + 1, 5, 4); R(col, x, y, 4, 4); R('#fff6', x, y, 4, 1) }
    const t = this.t
    PLAN.forEach(([k, x, y, s], i) => { if (!this.built[i] || k === 'belt') return; x *= G; y *= G; s *= G
      R('#0006', x + 2, y + 2, s, s)
      if (k === 'sun') { R('#28406e', x + 1, y + 1, s - 2, s - 2); for (let q = 0; q < 3; q++) R('#4f74b5', x + 2 + q * 6, y + 2, 5, s - 4); R('#a9c8f5', x + 2, y + 2, 5, 2) }
      if (k === 'drill') { R('#a86b25', x + 1, y + 1, s - 2, s - 2); R('#d98f35', x + 3, y + 3, s - 6, s - 6); gear(c, x + 15, y + 15, 9, t * 3, '#4a4a50') }
      if (k === 'oven') { R('#77706a', x + 1, y, s - 2, s - 1); R('#a39a91', x + 2, y + 1, s - 4, 4); R(Math.sin(t * 13) > 0 ? '#ffb02e' : '#ff7a1a', x + 6, y + 10, 8, 6) }
      if (k === 'make') { R('#6c7178', x + 1, y + 1, s - 2, s - 2); R('#8f959d', x + 2, y + 2, s - 4, 3); gear(c, x + 15, y + 16, 9, t * 2.4, '#c9ced4'); R(y > 40 ? '#ff5a5a' : '#4ade80', x + 12, y + 13, 6, 6) }
      if (k === 'silo') { R('#8b8f96', x, y, s, s); R('#5c6067', x + 3, y + 3, s - 6, s - 6); R('#1f2024', x + 7, y + 7, s - 14, s - 14); R('#26272c', x + 2, y + s - 3, s - 4, 2); R('#4ade80', x + 2, y + s - 3, (s - 4) * Math.min(1, this.made / 32), 2) } })
    const arm = (x, y, d) => { const a = Math.sin(t * 5 + x) * 1.2 + d; c.strokeStyle = '#e0a92e'; c.lineWidth = 2; c.beginPath(); c.moveTo(x, y); c.lineTo(x + Math.sin(a) * 7, y + Math.cos(a) * 7); c.stroke(); R('#3b3b40', x - 2, y - 2, 4, 4) }
    if (this.built[PLAN.findIndex(p => p[0] === 'make')]) arm(114, 45, 1.57); if (this.built[PLAN.length - 3]) arm(65, 79, 0)
    for (const [x, y] of this.extra) { const g = c.createRadialGradient(x * G + 5, y * G + 4, 1, x * G + 5, y * G + 4, 18); g.addColorStop(0, '#fff2b0aa'); g.addColorStop(1, '#fff2b000'); c.fillStyle = g; c.fillRect(x * G - 14, y * G - 14, 38, 38); R('#3b3b40', x * G + 4, y * G + 4, 2, 6); R('#fff6c9', x * G + 2, y * G + 1, 6, 4) }
    this.cur.forEach((p, i) => { const x = Math.round(p.x), y = Math.round(p.y), s = p.going ? Math.sin(t * 14) * 1.6 : 0; R('#0006', x - 3, y + 1, 8, 2); R('#33302e', x - 2, y - 2 + Math.max(0, s), 2, 4); R('#33302e', x + 1, y - 2 + Math.max(0, -s), 2, 4); R(COL[i], x - 3, y - 8, 7, 6); R('#e0ac86', x - 2, y - 12, 5, 4); R('#f2e8cf', x - 2, y - 13, 5, 2); R('#6b6b70', p.left ? x + 3 : x - 4, y - 8, 2, 5) })
    for (const s of this.smoke) { c.fillStyle = `rgba(225,220,214,${.4 * (1 - s.t / 1.6)})`; c.beginPath(); c.arc(s.x, s.y, 2 + s.t * 3, 0, 7); c.fill() }
    if (this.rocket) { const q = this.rocket, y = 74 - Math.max(0, q - 1) ** 2.2 * 9, x = 25 + (q > 1 && q < 2.5 ? Math.sin(t * 60) * .8 : 0); if (q > .8) for (let i = 0; i < 14; i++) { c.fillStyle = ['#fff3b0', '#ffb02e', '#ff6a1a', '#d8d4ce99'][i % 4]; c.beginPath(); c.arc(x + (noise(i, t * 30 | 0) - .5) * (6 + i), y + 12 + i * 2.4, 4 + i * .3, 0, 7); c.fill() } R('#e9ecef', x - 5, y - 20, 10, 30); R('#b9bec5', x + 2, y - 20, 3, 30); c.fillStyle = '#ff4d6d'; c.beginPath(); c.moveTo(x - 5, y - 20); c.lineTo(x, y - 30); c.lineTo(x + 5, y - 20); c.fill(); R('#ff4d6d', x - 8, y + 4, 3, 7); R('#ff4d6d', x + 5, y + 4, 3, 7); R('#38bdf8', x - 2, y - 15, 4, 4); if (q > 1.6) text(c, 'rocket launched!', 86, 46, '#fff6c9', 1, '#000a', true) }
  }
}
function gear(c, x, y, r, a, f) { c.fillStyle = f; c.beginPath(); for (let i = 0; i < 16; i++) { const q = a + i * Math.PI / 8, R = i % 4 < 2 ? r : r * .74; c.lineTo(x + Math.cos(q) * R, y + Math.sin(q) * R) } c.fill() }

// ---- base builder: gold against blue ----
const SIDE = 34, FIELD = W - SIDE, BASE = [[20, 78], [106, 20]], TEAM = [['#e0b13a', '#8f6a17'], ['#3f8fe0', '#1f4f8a']]
export class Command extends Flat {
  static title = 'Base builder'; static app = 'basebuilder'; static port = 'UDP 8086'
  speed = 200
  constructor(...a) { super(...a); this.reset(); for (const t of [0, 1]) for (let i = 0; i < 4; i++) this.add(t, t * 1000 + i, BASE[t][0] + (t ? -14 : 14) + i * 5, BASE[t][1] + (t ? 12 : -12) + i * 3); this.n = 10; this.think = 1 + this.me; this.money = 5000 }
  reset() { this.u = []; this.hp = [100, 100]; this.fx = []; this.shots = []; this.beam = null; this.over = 0; this.build = 0; this.charge = 9 + this.me * 7 }
  add(t, id, x, y) { this.u.push({ t, id, x, y, gx: x, gy: y, a: t ? 2.4 : -.8, hp: 3, cool: rnd(1) }) }
  tick(dt) {
    super.tick(dt); const me = this.me
    for (const u of this.u) {
      const dx = u.gx - u.x, dy = u.gy - u.y, d = Math.hypot(dx, dy); let foe = null, best = 30
      for (const v of this.u) if (v.t !== u.t) { const q = Math.hypot(v.x - u.x, v.y - u.y); if (q < best) { best = q; foe = v } }
      const B = BASE[1 - u.t]; if (!foe && Math.hypot(B[0] - u.x, B[1] - u.y) < 27) foe = { base: true, x: B[0], y: B[1] }
      u.foe = foe; if (d > 1.5 && (!foe || this.mine > 0 && u.t === me)) { const s = Math.min(d, dt * 13); u.x += dx / d * s; u.y += dy / d * s; const q = Math.atan2(dy, dx); u.a += ((q - u.a + Math.PI * 3) % (Math.PI * 2) - Math.PI) * Math.min(1, dt * 6) }
      for (const v of this.u) if (v !== u) { const q = Math.hypot(v.x - u.x, v.y - u.y); if (q < 7 && q > .01) { u.x += (u.x - v.x) / q * dt * 9; u.y += (u.y - v.y) / q * dt * 9 } }
      u.x = Math.max(5, Math.min(FIELD - 5, u.x)); u.y = Math.max(5, Math.min(H - 5, u.y))
      if (u.t === me && foe && !this.over && (u.cool -= dt) < 0) { u.cool = .9 + rnd(.9); this.say({ k: 'fire', id: u.id, at: foe.base ? -1 : foe.id, hit: Math.random() < .7 }) }
    }
    this.build += dt / 2.6; this.money += dt * 90 | 0
    if (this.build > 1) { this.build = 0; if (this.u.filter(u => u.t === me).length < 9 && !this.over) { this.money -= 700; this.say({ k: 'make', id: me * 1000 + this.n++, x: BASE[me][0] + (me ? -13 : 13), y: BASE[me][1] + (me ? 9 : -9) }) } }
    if (this.mine < 0 && (this.think -= dt) < 0) { this.think = 4 + rnd(3); const home = Math.random() < .25, B = BASE[home ? me : 1 - me]; this.order(B[0] + rnd(36) - 18 + (me ? 12 : -12) * !home, B[1] + rnd(36) - 18) }
    if ((this.charge -= dt) < 0 && !this.over) { this.charge = 19 + rnd(8); const foes = this.u.filter(u => u.t !== me), v = foes[rnd(foes.length) | 0]; if (v) this.say({ k: 'beam', x: v.x | 0, y: v.y | 0 }) }
    if (this.beam) { const b = this.beam; b.t += dt; b.x += dt * 7 * b.d; if (b.t > .7) { for (const u of this.u) if (Math.hypot(u.x - b.x, u.y - b.y) < 9) u.hp = 0; if (Math.random() < dt * 30) this.boom(b.x + rnd(10) - 5, b.y + rnd(10) - 5, 3) } if (b.t > 3) this.beam = null }
    for (const u of this.u) if (u.hp <= 0) this.boom(u.x, u.y, 7)
    this.u = this.u.filter(u => u.hp > 0); this.fx = this.fx.filter(f => (f.t += dt) < f.life); this.shots = this.shots.filter(s => (s.t += dt) < .16)
    if (me === 0) { const l = this.hp.findIndex(h => h <= 0); if (l >= 0 && !this.over) this.say({ k: 'won', by: 1 - l }); if (this.over > 5) this.say({ k: 'new' }) }
    if (this.over) { this.over += dt; if (Math.random() < dt * 9 && this.over < 3) { const B = BASE[1 - this.by]; this.boom(B[0] + rnd(30) - 15, B[1] + rnd(24) - 12, 6) } }
  }
  boom(x, y, r) { for (let i = 0; i < r * 2; i++) this.fx.push({ x, y, vx: rnd(36) - 18, vy: rnd(36) - 24, t: 0, life: .3 + rnd(.5), r: 1 + rnd(r / 2), c: ['#fff3b0', '#ffb02e', '#ff6a1a', '#4b4640'][i % 4] }) }
  order(x, y) { x = Math.max(6, Math.min(FIELD - 6, x)); y = Math.max(6, Math.min(H - 6, y)); this.say({ k: 'go', x: x | 0, y: y | 0 }) }
  click(x, y) { this.hold(); this.a.gx = x; this.a.gy = y; if (x < FIELD) { this.order(x, y); this.mark = { x, y, t: 0 } } else if (this.u.filter(u => u.t === this.me).length < 14) { this.money -= 700; this.say({ k: 'make', id: this.me * 1000 + this.n++, x: BASE[this.me][0] + (this.me ? -13 : 13), y: BASE[this.me][1] + (this.me ? 9 : -9) }) } }
  hear(m, who) {
    if (m.k === 'make') this.add(who, m.id, m.x, m.y)
    if (m.k === 'go') this.u.filter(u => u.t === who).forEach((u, i) => { u.gx = m.x + (i % 3 - 1) * 9; u.gy = m.y + ((i / 3 | 0) - 1) * 8 })
    if (m.k === 'fire') { const u = this.u.find(u => u.id === m.id), v = m.at < 0 ? { x: BASE[1 - who][0] + rnd(12) - 6, y: BASE[1 - who][1] + rnd(10) - 5 } : this.u.find(u => u.id === m.at); if (m.hit && m.at < 0) this.hp[1 - who] = Math.max(0, this.hp[1 - who] - 2); if (!u || !v) return; this.shots.push({ x: u.x, y: u.y, X: v.x + (m.hit ? 0 : 5), Y: v.y + (m.hit ? 0 : 4), t: 0 }); if (m.hit && m.at >= 0) v.hp--; this.boom(v.x + (m.hit ? 0 : 5), v.y + (m.hit ? 0 : 4), 2) }
    if (m.k === 'beam') this.beam = { x: m.x - 10 * (who ? -1 : 1), y: m.y, d: who ? -1 : 1, t: 0 }
    if (m.k === 'won') { this.over = .01; this.by = m.by }
    if (m.k === 'new') { this.reset(); for (const t of [0, 1]) for (let i = 0; i < 4; i++) this.add(t, t * 1000 + 500 + i, BASE[t][0] + (t ? -14 : 14) + i * 5, BASE[t][1] + (t ? 12 : -12) + i * 3) }
    if (m.k === 'all') { this.hp = m.hp; this.u = m.u.map(u => ({ ...u, foe: null })); this.over = m.o; this.by = m.by }
  }
  sync() { return { k: 'all', hp: this.hp, u: this.u.map(({ foe, ...u }) => u), o: this.over, by: this.by } }
  draw(dt) {
    const c = this.ctx, R = (f, x, y, w, h) => { c.fillStyle = f; c.fillRect(Math.round(x), Math.round(y), w, h) }, t = this.t, me = this.me
    if (!Command.ground) { Command.ground = []; for (let y = 0; y < 50; y++) for (let x = 0; x < 63; x++) { const road = Math.abs(y - 25 - Math.sin(x * .09) * 9) < 3, n = noise(x >> 2, y >> 2, 2) * .5 + noise(x, y, 2) * .5; Command.ground.push(road ? n > .5 ? '#a89465' : '#9f8b5e' : n > .68 ? '#8f9a55' : n > .38 ? '#bda56c' : '#b1985f') } }
    Command.ground.forEach((f, i) => R(f, i % 63 * 2, (i / 63 | 0) * 2, 2, 2))
    for (let i = 0; i < 12; i++) { const x = 12 + noise(i, 1) * 104, y = 8 + noise(i, 2) * 84; if (BASE.some(b => Math.hypot(b[0] - x, b[1] - y) < 24)) continue; R('#0003', x - 2, y + 3, 7, 2); R('#4c6b34', x - 2, y - 3, 6, 6); R('#67893f', x - 1, y - 4, 4, 3) }
    BASE.forEach(([x, y], i) => { const [a, b] = TEAM[i], dead = this.hp[i] <= 0; R('#8d8875', x - 17, y - 13, 34, 27); R('#a39e88', x - 16, y - 12, 32, 25); R('#0004', x - 9, y - 6, 20, 15); R(dead ? '#4b4640' : b, x - 11, y - 9, 20, 15); R(dead ? '#5d574f' : a, x - 11, y - 11, 20, 11); R('#fff5', x - 9, y - 10, 5, 2); R('#23242a', x - 4, y, 7, 6); R('#7a7564', x + 10, y - 10, 5, 9); R(a, x + 11, y - 12 + Math.sin(t * 2 + i) * 1, 3, 3); R('#1b1725', x - 11, y - 15, 20, 2); R(this.hp[i] > 40 ? '#4ade80' : '#ff4d6d', x - 11, y - 15, this.hp[i] / 5, 2)
      const q = (Math.sin(t * .5 + i) + 1) / 2, hx = x + (i ? -1 : 1) * (18 + q * 20), hy = y + (i ? 1 : -1) * 2 + (i ? 9 : -2); R('#0004', hx - 3, hy + 3, 8, 2); R(b, hx - 4, hy - 3, 8, 6); R('#e6d37a', hx - 2, hy - 2, 4, 4) })
    for (const u of this.u) { const [a, b] = TEAM[u.t], x = Math.round(u.x), y = Math.round(u.y); c.save(); c.translate(x, y); R('#0004', -3, 2, 8, 3); c.rotate(u.a); R('#2b2a26', -4, -4, 8, 8); R(b, -4, -3, 8, 6); R(a, -3, -2, 6, 4); c.restore(); c.save(); c.translate(x, y); c.rotate(u.foe ? Math.atan2(u.foe.y - u.y, u.foe.x - u.x) : u.a); R('#23242a', 0, -1, 7, 1); R(a, -2, -2, 4, 4); R('#fff6', -2, -2, 4, 1); c.restore(); if (u.t === me && this.mine > 0) { c.strokeStyle = '#bfffbf'; c.lineWidth = 1; c.strokeRect(x - 5.5, y - 5.5, 11, 11) } }
    for (const s of this.shots) { const q = s.t / .16; R('#fff3b0', s.x + (s.X - s.x) * q - 1, s.y + (s.Y - s.y) * q - 1, 3, 3); if (s.t < .06) R('#ffb02e', s.x - 2, s.y - 2, 5, 5) }
    for (const f of this.fx) { f.x += f.vx * dt; f.y += f.vy * dt; c.globalAlpha = 1 - f.t / f.life; c.fillStyle = f.c; c.beginPath(); c.arc(f.x, f.y, f.r + f.t * 4, 0, 7); c.fill(); c.globalAlpha = 1 }
    if (this.beam) { const b = this.beam, w = Math.min(1, b.t / .7) * 7; if (b.t > .2) { c.fillStyle = '#ff8a3d55'; c.fillRect(b.x - w, 0, w * 2, b.y); c.fillStyle = '#fff3c4'; c.fillRect(b.x - w / 3, 0, w / 1.5, b.y); c.fillStyle = '#ffd23f99'; c.beginPath(); c.ellipse(b.x, b.y, w * 1.5, w * .8, 0, 0, 7); c.fill() } }
    if (this.mark && (this.mark.t += dt) < .6) { c.strokeStyle = '#4ade80'; c.beginPath(); c.arc(this.mark.x, this.mark.y, 8 - this.mark.t * 12, 0, 7); c.stroke() }
    // the sidebar
    R('#3a3f45', FIELD, 0, SIDE, H); R('#5b626b', FIELD, 0, 1, H); R('#14171a', FIELD + 3, 9, 28, 24)
    R('#2f3a24', FIELD + 4, 10, 26, 22); BASE.forEach((b, i) => R(TEAM[i][0], FIELD + 4 + b[0] * .2 - 1, 10 + b[1] * .22 - 1, 4, 4)); for (const u of this.u) R(TEAM[u.t][0], FIELD + 4 + u.x * .2, 10 + u.y * .22, 1, 1)
    text(c, '$' + this.money, FIELD + 4, 2, '#bfffbf')
    for (let i = 0; i < 6; i++) { const x = FIELD + 3 + i % 2 * 15, y = 37 + (i / 2 | 0) * 16; R('#22262a', x, y, 13, 14); R(['#8d8875', '#a39e88', TEAM[me][0], '#67893f', '#c9ced4', '#ff8a3d'][i], x + 3, y + 4, 7, 5); if (i === 2) R('#0009', x, y, 13, 14 * (1 - this.build)) }
    R('#14171a', FIELD + 3, 88, 28, 4); R('#4ade80', FIELD + 3, 88, 22, 4); text(c, 'power', FIELD + 7, 94, '#bfffbf')
    if (this.mine > 0) { const x = Math.round(this.a.gx), y = Math.round(this.a.gy); for (const [f, o] of [['#1b1725', 1], ['#fff', 0]]) { R(f, x - 4, y + o, 3, 1); R(f, x + 2, y + o, 3, 1); R(f, x + o, y - 4, 1, 3); R(f, x + o, y + 2, 1, 3) } }
    if (this.over) text(c, this.by === me ? 'victory!' : 'defeat', FIELD / 2, 44, this.by === me ? '#ffd23f' : '#ff4d6d', 3, '#000a', true)
  }
}
export const games2d = [Paint, Factory, Command]
