import { W, H, World, View, blocks, speck, hex, noise, sky, figure, text } from './voxel.js'
const turn = (a, b) => ((b - a + Math.PI * 3) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2) - Math.PI
const COL = ['#ff4d6d', '#38bdf8']

/** What every first-person game shares: I move myself and tell the other computer, and it does the same. */
class Walker {
  constructor(me, send, ctx) { this.me = me; this.send = send; this.ctx = ctx; this.view = new View(ctx); this.t = 0; this.tell = 0; this.mine = 0; this.keys = {}; this.look = 0; this.fx = []; this.recoil = 0 }
  get a() { return this.p[this.me] }
  get b() { return this.p[1 - this.me] }
  tick(dt) {
    this.t += dt; this.mine -= dt; this.recoil = Math.max(0, this.recoil - dt * 5)
    const { a, b } = this, x = a.x, z = a.z
    if (this.mine > 0) this.drive(a, dt); else this.bot(a, dt)
    a.y += (this.ground(a) - a.y) * Math.min(1, dt * 9)
    a.step = (a.step ?? 0) + Math.hypot(a.x - x, a.z - z) * 4
    const k = Math.min(1, dt * 7), bx = b.x, bz = b.z, g = b.goal
    if (g) { if (Math.hypot(g.x - b.x, g.z - b.z) > 6) Object.assign(b, g); b.x += (g.x - b.x) * k; b.y += (g.y - b.y) * k; b.z += (g.z - b.z) * k; b.yaw += turn(b.yaw, g.yaw) * k; b.pitch += (g.pitch - b.pitch) * k; b.step = (b.step ?? 0) + Math.hypot(b.x - bx, b.z - bz) * 4 }
    if ((this.tell -= dt) < 0) { this.tell = .22; this.send({ k: 'at', x: +a.x.toFixed(2), y: +a.y.toFixed(2), z: +a.z.toFixed(2), yaw: +a.yaw.toFixed(2), pitch: +a.pitch.toFixed(2) }) }
    this.fx = this.fx.filter(f => (f.t += dt) < f.life)
  }
  drive(a, dt) {
    const k = this.keys
    a.yaw += ((k.r ? 1 : 0) - (k.l ? 1 : 0) + this.look) * dt * 2.1
    const go = (k.u ? 1 : 0) - (k.d ? 1 : 0), s = dt * 3.4 * go, nx = a.x + Math.sin(a.yaw) * s, nz = a.z + Math.cos(a.yaw) * s
    if (this.free(nx, a.z, a)) a.x = nx; if (this.free(a.x, nz, a)) a.z = nz
  }
  hold() { this.mine = 8 }
  key(k, on) { this.hold(); if (k === 'act') { if (on) this.click(W / 2, H / 2) } else this.keys[k] = on }
  steer(x) { if (this.mine > 0) this.look = Math.abs(x) < .45 ? 0 : (x - Math.sign(x) * .45) * 1.5 }
  aimTo(a, yaw, pitch, dt, v = 3.5) { const d = turn(a.yaw, yaw); a.yaw += Math.sign(d) * Math.min(Math.abs(d), dt * v); a.pitch += (pitch - a.pitch) * Math.min(1, dt * v); return Math.abs(d) }
  eye() { const a = this.a, bob = Math.sin((a.step ?? 0) * 2) * .035; this.view.aim(a.x, a.y + 1.62 + bob, a.z, a.yaw, a.pitch) }
  got(m) { if (m.k === 'at') this.b.goal = m; else this.hear(m, 1 - this.me) }
  /** Do it here at once, and tell the other computer. */
  say(m) { this.hear(m, this.me); this.send(m) }
}

// ---- blocks: two friends build a hut ----
const B = { grass: 1, dirt: 2, stone: 3, log: 4, leaf: 5, plank: 6, glass: 7, roof: 8, lamp: 9, wool: 10, water: 14, sand: 15 }
const wool = ['#ff4d6d', '#ffd23f', '#818cf8', '#4ade80']
const grassTop = speck('#4db596', 30), dirt = speck('#8a5f3d', 34, 2), planks = speck('#b98a52', 16, 3)
const blockTex = blocks([
  (x, y, f) => f === 0 ? grassTop(x, y, f) : f === 3 || y > 1 + (noise(x, 5) > .5) ? dirt(x, y, f) : grassTop(x, y, f), dirt, speck('#8b8b92', 30, 4),
  (x, y, f) => f % 3 === 0 ? speck('#c9a46a', 20)(x, y, f) : speck(x % 3 ? '#6b4a2b' : '#543a22', 18)(x, y, f), speck('#f08fb8', 44, 6),
  (x, y, f) => y % 4 === 3 ? hex('#7c5930') : planks(x, y, f), (x, y) => x === 0 || y === 0 || x === 7 || y === 7 ? hex('#dff3fa') : x === y || x === y - 1 ? hex('#c4ecfb') : hex('#8fd0ee'),
  (x, y) => y % 4 === 3 || (x + (y > 3 ? 4 : 0)) % 8 === 0 ? hex('#7d2e22') : hex('#b5482f'), (x, y) => x > 1 && x < 6 && y > 1 && y < 6 ? hex('#fff6c9') : hex('#e3a53a'), ...wool.map((c, i) => speck(c, 20, i + 7)), speck('#3f7fdc', 18, 12), speck('#dccb95', 18, 13)])

class Blocks extends Walker {
  static title = 'Blocks'; static app = 'blocks'; static port = 'UDP 25565'
  constructor(...a) {
    super(...a)
    const w = this.w = new World(28, 16, 28), c = 14
    for (let x = 0; x < 28; x++) for (let z = 0; z < 28; z++) {
      const r = Math.hypot(x + .5 - c, z + .5 - c), h = r < 10.5 ? 4 : Math.round(4 + (r - 10.5) * .4 * (1 + Math.sin(x * .5) * Math.cos(z * .6)))
      const pond = Math.hypot(x - 22, z - 7) < 3.2
      for (let y = 0; y <= h; y++) w.set(x, y, z, y === h ? pond ? B.water : Math.hypot(x - 22, z - 7) < 4.6 ? B.sand : B.grass : y > h - 2 ? B.dirt : B.stone)
    }
    for (const [x, z, t] of [[3, 5, 4], [24, 23, 5], [4, 22, 4], [13, 2, 5], [25, 14, 4], [14, 26, 4]]) {
      const y = w.top(x, z) + 1; for (let i = 0; i < t; i++) w.set(x, y + i, z, B.log)
      for (let a = -2; a < 3; a++) for (let b = -2; b < 3; b++) for (let j = 0; j < 3; j++) if (Math.abs(a) + Math.abs(b) + j < 4 && !w.get(x + a, y + t - 1 + j, z + b)) w.set(x + a, y + t - 1 + j, z + b, B.leaf)
    }
    const P = this.plan = [], y = 5, x0 = 11, x1 = 16, z0 = 11, z1 = 16
    for (let x = x0; x <= x1; x++) for (let z = z0; z <= z1; z++) P.push([x, 4, z, B.plank])
    for (let j = 0; j < 3; j++) for (let x = x0; x <= x1; x++) for (let z = z0; z <= z1; z++) {
      const ex = x === x0 || x === x1, ez = z === z0 || z === z1; if (!ex && !ez) continue
      if (z === z0 && x === 13 && j < 2) continue
      P.push([x, y + j, z, ex && ez ? B.log : j === 1 && (x === 14 && z === z1 || z === 13 || z === 14 || x === 15 && ez) ? B.glass : B.plank])
    }
    for (let j = 0; j < 4; j++) for (let x = x0 - 1; x <= x1 + 1; x++) for (let z = z0 - 1 + j; z <= z1 + 1 - j; z++) if (z === z0 - 1 + j || z === z1 + 1 - j || x === x0 || x === x1) P.push([x, y + 3 + j, z, x === x0 || x === x1 ? z === z0 - 1 + j || z === z1 + 1 - j ? B.roof : B.plank : B.roof])
    P.push([12, 7, 10, B.lamp], [14, 7, 10, B.lamp])
    this.p = [0, 1].map(i => ({ x: c + Math.sin(i * 3) * 8.8, z: c - Math.cos(i * 3) * 8.8, y: 5, yaw: 0, pitch: 0, ang: i * 3 })); this.wait = .4; this.done = 0; this.slot = 0
    for (const q of P.filter((_, i) => i < 62)) w.set(...q)
  }
  ground(a) { const y = this.w.top(a.x, a.z) + 1; return y - a.y > 1.3 ? a.y : y }
  free(x, z, a) { return x > 1 && z > 1 && x < 27 && z < 27 && this.w.top(x, z) + 1 - a.y < 1.3 }
  next(mine) { const i = this.plan.findIndex((q, i) => (!mine || i % 2 === this.me) && this.w.get(q[0], q[1], q[2]) !== q[3]); return this.plan[i] }
  bot(a, dt) {
    a.ang += dt * (this.me ? .17 : .2); const r = 8.8 + Math.sin(this.t * .3 + this.me) * .8
    a.x += (14 + Math.sin(a.ang) * r - a.x) * Math.min(1, dt * 1.5); a.z += (14 - Math.cos(a.ang) * r - a.z) * Math.min(1, dt * 1.5)
    const q = this.next(true), v = this.visitor, to = v ? [v.x, v.y + 1, v.z] : q ?? [14, 7.5, 14], dx = to[0] + .5 - a.x, dy = to[1] + .5 - a.y - 1.6, dz = to[2] + .5 - a.z
    const off = this.aimTo(a, Math.atan2(dx, dz), Math.atan2(dy, Math.hypot(dx, dz)) * .8, dt, 2.4)
    if (q && !v && (this.wait -= dt) < 0 && off < .5) { this.wait = .34 + Math.random() * .25; this.say({ k: 'b', x: q[0], y: q[1], z: q[2], v: q[3] }) }
  }
  tick(dt) {
    super.tick(dt)
    const v = this.visitor
    if (v) { const d = Math.hypot(14 - v.x, 14 - v.z); if (d > 3.6) { v.x += (14 - v.x) / d * dt * 1.5; v.z += (14 - v.z) / d * dt * 1.5; v.step += dt * 7 } else v.fuse += dt; v.y = this.w.top(v.x, v.z) + 1; v.yaw = Math.atan2(14 - v.x, 14 - v.z) }
    if (this.me === 0) { if (v?.fuse > 1.5) this.say({ k: 'boom', x: 14 + Math.round(Math.random() * 3 - 1.5), y: 7, z: 12 + Math.round(Math.random() * 3) }); else if (!v && !this.next()) { if ((this.done += dt) > 2.5) { this.done = 0; this.send(this.sync()); this.say({ k: 'visit', s: Math.random() > .5 ? 1 : -1 }) } } }
  }
  hear(m, who) {
    if (m.k === 'b') { this.w.set(m.x, m.y, m.z, m.v); if (who === this.me) this.recoil = 1; for (let i = 0; i < 5; i++) this.fx.push({ x: m.x + Math.random(), y: m.y + Math.random(), z: m.z + Math.random(), t: 0, life: .35, r: .07, c: hex(COL[who]) }) }
    if (m.k === 'visit') this.visitor = { x: 14 + 9 * m.s, y: 5, z: 7, yaw: 0, fuse: 0, step: 0 }
    if (m.k === 'boom') {
      this.visitor = null; this.flash = 1
      for (const q of this.plan) if (Math.hypot(q[0] - m.x, (q[1] - m.y) * .9, q[2] - m.z) < 3.9 && q[1] > 4) this.w.set(q[0], q[1], q[2], 0)
      for (let i = 0; i < 46; i++) this.fx.push({ x: m.x, y: m.y, z: m.z, vx: (Math.random() - .5) * 14, vy: Math.random() * 9, vz: (Math.random() - .5) * 14, t: 0, life: .6 + Math.random() * .8, r: .16 + Math.random() * .4, c: hex(['#ffd23f', '#ff8a3d', '#8b8b92', '#f2e8cf'][i % 4]) })
    }
    if (m.k === 'all') { this.w.d = Uint8Array.from(atob(m.w), c => c.charCodeAt(0)); this.visitor = null }
  }
  sync() { return { k: 'all', w: btoa(String.fromCharCode(...this.w.d)) } }
  click(x, y, alt) {
    this.hold(); this.eye(); const v = this.view, h = this.w.cast(v.x, v.y, v.zz, ...v.ray(x, y), 14); if (!h) return
    if (alt) { if (h.y > 0) this.say({ k: 'b', x: h.x, y: h.y, z: h.z, v: 0 }); return }
    const q = [h.x + h.n[0], h.y + h.n[1], h.z + h.n[2]]; if (Math.hypot(q[0] + .5 - this.a.x, q[2] + .5 - this.a.z) < 1) return
    this.slot = (this.slot + 1) % 4; this.say({ k: 'b', x: q[0], y: q[1], z: q[2], v: B.wool + this.slot })
  }
  draw(dt) {
    const v = this.view, { ctx, b } = this; this.eye()
    v.world(this.w, blockTex, Blocks.sky, [255, 208, 178], 34)
    v.person(b.x, b.y, b.z, b.yaw, figure(COL[1 - this.me], '#3d4a7a', '#d9a47c', null, b.step, '#b98a52'))
    const c = this.visitor; if (c) { const red = hex('#e11d48'), pale = hex('#fff3c4'), gold = hex('#ffb02e'), k = hex('#1b1725'); v.person(c.x, c.y, c.z, c.yaw, [[-.2, 0, -.08, -.08, .3, .08, k], [.08, 0, -.08, .2, .3, .08, k], [-.28, .3, -.28, .28, .6, .28, red], [-.28, .6, -.28, .28, .8, .28, pale], [-.28, .8, -.28, .28, 1.1, .28, red], [-.38, 1.1, -.38, .38, 1.22, .38, gold], [-.22, 1.22, -.22, .22, 1.42, .22, gold], [-.1, 1.42, -.1, .1, 1.62, .1, pale], [-.16, .86, .27, -.06, 1, .3, pale], [.06, .86, .27, .16, 1, .3, pale]], c.fuse ? Math.sin(c.fuse * 18) > 0 ? 1 : 0 : 0) }
    for (const f of this.fx) { if (f.vx !== undefined) { f.vy -= dt * 14; f.x += f.vx * dt; f.y += f.vy * dt; f.z += f.vz * dt } v.ball(f.x, f.y, f.z, f.r, f.c, 1 - f.t / f.life * .6) }
    v.show()
    const s = this.recoil * 7; ctx.fillStyle = '#c98f68'; ctx.fillRect(122 - s, 84 - s * .6, 11, 20); ctx.fillStyle = COL[this.me]; ctx.fillRect(124 - s, 93 - s * .6, 13, 12); ctx.fillStyle = this.mine > 0 ? wool[(this.slot + 1) % 4] : '#b98a52'; ctx.fillRect(112 - s, 75 - s * .6, 15, 14); ctx.fillStyle = '#fff3'; ctx.fillRect(112 - s, 75 - s * .6, 15, 4)
    for (let i = 0; i < 7; i++) { ctx.fillStyle = '#0007'; ctx.fillRect(38 + i * 12, 88, 11, 11); ctx.fillStyle = ['#b98a52', '#6b4a2b', '#8fd0ee', ...wool][i]; ctx.fillRect(41 + i * 12, 91, 5, 5) }
    ctx.strokeStyle = '#fff'; ctx.strokeRect(38.5 + (this.mine > 0 ? 3 + (this.slot + 1) % 4 : 0) * 12 - 1, 87.5, 12, 11)
    cross(ctx, '#fff')
    if (this.flash > 0) { ctx.fillStyle = `rgba(255,250,230,${this.flash})`; ctx.fillRect(0, 0, W, H); this.flash -= dt * 2.2 }
  }
}
Blocks.sky = sky('#7a6fd6', '#ffd0b2', (x, y, z) => { if (y <= .05) return; if (x > .35 && x < .5 && y > .48 && y < .6 && z > 0) return [255, 250, 214]; const u = Math.floor(x / y * 2.2), v = Math.floor(z / y * 2.2); return y > .12 && noise(u, v) > .8 ? [255, 232, 222] : null })
const cross = (ctx, c) => { ctx.fillStyle = c; ctx.fillRect(W / 2 - 3, H / 2, 2, 1); ctx.fillRect(W / 2 + 2, H / 2, 2, 1); ctx.fillRect(W / 2, H / 2 - 3, 1, 2); ctx.fillRect(W / 2, H / 2 + 2, 1, 2) }

// ---- two shooters ----
class Shooter extends Walker {
  constructor(...a) {
    super(...a); const C = this.C = this.constructor, n = C.map.length, w = this.w = new World(n, 7, n)
    C.map.forEach((r, z) => [...r].forEach((c, x) => (C.key[c] ?? []).forEach((v, y) => v && w.set(x, y, z, v))))
    this.n = n; this.p = [0, 1].map(i => ({ ...this.home(i), hp: 100, kills: 0, streak: 0, dead: 0 })); this.cool = 1; this.feed = []; this.rockets = []; this.ammo = C.clip
  }
  home(i) { const [x, z] = this.constructor.homes[i]; return { x: x + .5, y: 1, z: z + .5, yaw: i ? Math.PI : 0, pitch: 0, path: [] } }
  ok(x, z) { const w = this.w; x = Math.floor(x); z = Math.floor(z); return !!w.get(x, 0, z) && !w.get(x, 1, z) }
  free(x, z) { for (const [a, b] of [[.25, .25], [-.25, .25], [.25, -.25], [-.25, -.25]]) if (!this.ok(x + a, z + b)) return false; return true }
  ground() { return 1 + (this.C.hop ? Math.max(0, Math.sin(this.t * 4.2 + this.me * 2)) * .75 * (this.a.moving ? 1 : 0) : 0) }
  route(a, tx, tz) {
    const n = this.n, from = new Int32Array(n * n).fill(-1), s = Math.floor(a.z) * n + Math.floor(a.x), e = Math.floor(tz) * n + Math.floor(tx), q = [s]; from[s] = s
    for (let i = 0; i < q.length && from[e] < 0; i++) for (const d of [1, -1, n, -n]) { const c = q[i] + d; if (from[c] === -1 && this.ok(c % n, c / n)) { from[c] = q[i]; q.push(c) } }
    const out = []; if (from[e] < 0) return out
    for (let c = e; c !== s; c = from[c]) out.unshift([c % n + .5, Math.floor(c / n) + .5]); return out
  }
  sees(a, b) { const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z, d = Math.hypot(dx, dy, dz), h = this.w.cast(a.x, a.y + 1.5, a.z, dx / d, dy / d, dz / d, d); return !h || h.t > d }
  bot(a, dt) {
    const { b } = this; if (a.dead) return; this.cool -= dt
    const see = !b.dead && this.sees(a, b), dx = b.x - a.x, dz = b.z - a.z
    if (!a.path.length || (this.think = (this.think ?? 0) - dt) < 0) { this.think = 3 + Math.random() * 3; for (let i = 0; i < 12; i++) { const near = Math.random() < .55, x = near ? b.x + Math.random() * 8 - 4 : Math.random() * this.n, z = near ? b.z + Math.random() * 8 - 4 : Math.random() * this.n; if (x > 0 && z > 0 && x < this.n && z < this.n && this.ok(x, z)) { a.path = this.route(a, x, z); if (a.path.length) break } } }
    const g = a.path[0]; a.moving = !!g
    if (g) { const gx = g[0] - a.x, gz = g[1] - a.z, d = Math.hypot(gx, gz), s = Math.min(d, dt * this.C.speed * (see ? .6 : 1)); if (d < .12) a.path.shift(); else { a.x += gx / d * s; a.z += gz / d * s } if (!see) { const far = a.path[Math.min(2, a.path.length - 1)] ?? g; this.aimTo(a, Math.atan2(far[0] - a.x, far[1] - a.z), 0, dt, 4) } }
    if (see) { const off = this.aimTo(a, Math.atan2(dx, dz), Math.atan2(b.y - a.y, Math.hypot(dx, dz)) * .6, dt, 4.5); if (off < .09 && this.cool < 0) { this.cool = this.C.rate * (.8 + Math.random() * .8); this.fire(Math.random() < this.C.skill, [b.x + Math.random() - .5, b.y + .8, b.z + Math.random() - .5]) } }
  }
  tick(dt) {
    super.tick(dt); const { a } = this
    for (const p of this.p) if (p.dead) p.dead += dt
    if (a.dead > 2.2) this.say({ k: 'back', i: Math.random() > .5 ? 1 : 0 })
    for (const r of this.rockets) { r.t += dt; if (r.t >= r.d && !r.over) { r.over = true; this.burst(r.to, 1.1); if (r.hit) this.hurt(r.who, 60) } }
    this.rockets = this.rockets.filter(r => !r.over); this.feed = this.feed.filter(f => (f.t += dt) < 3.5)
  }
  click(x, y) {
    this.hold(); if (this.a.dead) return; this.eye(); const v = this.view, d = v.ray(x, y), b = v.spot(this.b.x, this.b.y + .9, this.b.z), h = this.w.cast(v.x, v.y, v.zz, ...d, 40), t = h?.t ?? 30
    const hit = !this.b.dead && b && b.d < t && Math.abs(x - b.x) < .5 * b.s + 3 && Math.abs(y - b.y) < 1 * b.s + 3, e = hit ? b.d : t; this.fire(hit, [v.x + d[0] * e, v.y + d[1] * e, v.zz + d[2] * e])
  }
  fire(hit, to) { this.say({ k: 'shot', hit, to: to.map(n => +n.toFixed(2)) }); if (--this.ammo < 1) this.ammo = this.C.clip }
  burst([x, y, z], r) { for (let i = 0; i < 16; i++) this.fx.push({ x: x + (Math.random() - .5) * r, y: y + (Math.random() - .5) * r, z: z + (Math.random() - .5) * r, vy: 1.5, t: 0, life: .25 + Math.random() * .4, r: .15 + Math.random() * r * .35, c: hex(this.C.boom[i % this.C.boom.length]) }) }
  hurt(who, n) {
    const s = this.p[who], v = this.p[1 - who]; if (v.dead) return; v.hp -= n; if (1 - who === this.me) this.ouch = 1
    if (v.hp > 0) return
    v.hp = 0; v.dead = .001; v.streak = 0; s.kills++; s.streak++; this.feed.push({ t: 0, who }); if (this.C.cheer && who === this.me) this.cheer = { t: 0, s: ['', 'FIRST BLOOD', 'DOUBLE KILL!', 'RAMPAGE!', 'UNSTOPPABLE!'][Math.min(4, s.streak)] }
  }
  hear(m, who) {
    const p = this.p[who]
    if (m.k === 'shot') {
      if (who === this.me) this.recoil = 1; p.flash = .09; const y = p.y + 1.35, rx = p.x + Math.cos(p.yaw) * .3, rz = p.z - Math.sin(p.yaw) * .3
      if (this.C.rocket) this.rockets.push({ who, hit: m.hit, from: [rx, y, rz], to: m.to, t: 0, d: Math.hypot(m.to[0] - rx, m.to[2] - rz) / 17 }); else { this.burst(m.to, .25); if (m.hit) this.hurt(who, 34) }
    }
    if (m.k === 'back') { Object.assign(p, this.home(m.i), { hp: 100, dead: 0, goal: null }); if (who === this.me) this.ammo = this.C.clip }
    if (m.k === 'score') this.p.forEach((q, i) => Object.assign(q, m.p[i]))
  }
  sync() { return { k: 'score', p: this.p.map(({ hp, kills }) => ({ hp: Math.max(1, hp), kills, dead: 0 })) } }
  draw(dt) {
    const { ctx, view: v, a, b, C } = this; this.eye(); if (a.dead) v.aim(a.x, a.y + Math.max(.35, 1.6 - a.dead * 3), a.z, a.yaw, .25)
    v.world(this.w, C.tex, C.sky, C.fog, C.far)
    if (!b.dead) v.person(b.x, b.y, b.z, b.yaw, C.body[1 - this.me](b.step)); else if (b.dead < 1.4) v.person(b.x, b.y - .1, b.z, b.yaw, C.body[1 - this.me](0).map(q => [q[0], q[2] * .4 + .15, -q[4], q[3], q[5] * .4 + .2, -q[1], q[6]]))
    for (const p of this.p) { if (p.flash > 0) { p.flash -= dt; if (p === b) v.ball(b.x + Math.sin(b.yaw) * .9 + Math.cos(b.yaw) * .3, b.y + 1.3, b.z + Math.cos(b.yaw) * .9 - Math.sin(b.yaw) * .3, .28, [255, 210, 90]) } }
    for (const r of this.rockets) for (let i = 0; i < 6; i++) { const q = Math.max(0, (r.t - i * .035) / r.d), c = hex(i ? COL[r.who] : '#ffffff'); v.ball(r.from[0] + (r.to[0] - r.from[0]) * q, r.from[1] + (r.to[1] - r.from[1]) * q, r.from[2] + (r.to[2] - r.from[2]) * q, .24 - i * .03, c, 1 - i * .14) }
    for (const f of this.fx) { f.y += (f.vy ?? 0) * dt; v.ball(f.x, f.y, f.z, f.r * (1 + f.t), f.c, 1 - f.t / f.life) }
    v.show()
    if (!a.dead) { C.gun(ctx, this.recoil, a.flash > 0, this.me, Math.sin((a.step ?? 0)) * 1.5); cross(ctx, C.ink) }
    if (this.ouch > 0) { ctx.fillStyle = `rgba(225,29,72,${this.ouch * .4})`; ctx.fillRect(0, 0, W, H); this.ouch -= dt * 2.5 }
    text(ctx, '+' + Math.max(0, a.hp), 5, 90, a.hp < 40 ? '#ff4d6d' : C.ink, 1); text(ctx, (C.rocket ? '' : this.ammo + '/') + (C.rocket ? this.ammo : 90), 132, 90, C.ink, 1)
    text(ctx, this.p[this.me].kills + ' - ' + this.p[1 - this.me].kills, W / 2, 4, C.ink, 1, '#0008', true)
    this.feed.slice(-2).forEach((f, i) => { const n = f.who === this.me ? 'YOU > SAM' : 'SAM > YOU', m = this.me ? n.replace('SAM', 'ALEX') : n; text(ctx, m, W - 5 - m.length * 4, 4 + i * 8, COL[f.who], 1) })
    if (this.cheer && (this.cheer.t += dt) < 1.8) text(ctx, this.cheer.s, W / 2, 24, '#ffd23f', 2, '#7c1d3f', true)
    if (a.dead) text(ctx, this.C.cheer ? 'FRAGGED' : 'YOU DIED', W / 2, 44, '#ff4d6d', 2, '#000a', true)
  }
}

const sandWall = speck('#d9b97f', 18, 3)
class Dust extends Shooter {
  static title = 'Bomb site'; static app = 'bombsite'; static port = 'UDP 27015'
  static map = ['########################', '#......#.........#.....#', '#......#.........#.....#', '#..c.......cC..........#', '#......#.........#..C..#', '#......#.........#.....#', '####.######..######.####', '#...........c..........#', '#......................#', '#..CC..................#', '#..C...####..####...c..#', '#......#........#......#', '#......#........#......#', '#...c..####..####......#', '#..................C...#', '#......................#', '#..........c...........#', '####.######..######.####', '#......#.........#.....#', '#......#.........#..c..#', '#..C...................#', '#......#....cc...#.....#', '#......#.........#.....#', '########################']
  static key = { '#': [1, 2, 2, 2, 3], '.': [1], c: [1, 4], C: [1, 4, 4] }
  static homes = [[4, 2], [19, 21]]; static clip = 30; static speed = 3.1; static rate = .55; static skill = .42; static boom = ['#ffe08a', '#d9b97f', '#a98a56']; static far = 34; static fog = [236, 214, 168]; static ink = '#eaffb0'
  static tex = blocks([speck('#d8bd88', 22, 1), (x, y, f) => (y === 7 || (x + (y > 3 ? 4 : 0)) % 8 === 0 || y === 3) ? hex('#b8965c') : sandWall(x, y, f), speck('#c7a469', 14, 5), (x, y, f) => x === 0 || y === 0 || x === 7 || y === 7 ? hex('#5e4526') : x === y ? hex('#6f5330') : speck('#94713f', 18)(x, y, f)])
  static sky = sky('#6fa8dc', '#f0dcb2')
  static body = [s => figure('#5b6b3a', '#46502f', '#d9a47c', '#7c3a2e', s, '#222222'), s => figure('#27456f', '#1d2f4d', '#d9a47c', '#16243c', s, '#222222')]
  static gun(c, k, flash, me, bob) { const x = 96 + k * 3 + bob, y = 70 + k * 4 + Math.abs(bob); if (flash) { c.fillStyle = '#fff3b0'; c.beginPath(); c.arc(x - 9, y - 1, 8, 0, 7); c.fill(); c.fillStyle = '#ffb347'; c.beginPath(); c.arc(x - 9, y - 1, 4, 0, 7); c.fill() } c.fillStyle = '#23242a'; c.beginPath(); c.moveTo(x - 9, y - 3); c.lineTo(x + 30, y + 11); c.lineTo(x + 44, y + 34); c.lineTo(x + 18, y + 34); c.lineTo(x - 8, y + 2); c.fill(); c.fillStyle = '#4a4d57'; c.fillRect(x + 2, y - 1, 15, 3); c.fillStyle = '#7a4a24'; c.beginPath(); c.moveTo(x + 9, y + 11); c.lineTo(x + 19, y + 14); c.lineTo(x + 15, y + 34); c.lineTo(x + 5, y + 32); c.fill(); c.fillStyle = '#c98f68'; c.fillRect(x + 22, y + 15, 14, 9) }
}
const steel = speck('#4a4666', 14, 8)
class Arena extends Shooter {
  static title = 'Arena'; static app = 'arena'; static port = 'UDP 7777'
  static map = ['                      ', '  ......      ......  ', '  ......      ......  ', '  ..p...oooooo...p..  ', '  ......      ......  ', '  ......      ......  ', '    oo          oo    ', '    oo  ......  oo    ', '    oo ........ oo    ', '    oo ..p..p.. oo    ', '    ooo........ooo    ', '    ooo........ooo    ', '    oo ..p..p.. oo    ', '    oo ........ oo    ', '    oo  ......  oo    ', '    oo          oo    ', '  ......      ......  ', '  ......      ......  ', '  ..p...oooooo...p..  ', '  ......      ......  ', '  ......      ......  ', '                      ']
  static key = { ' ': [], '.': [1], o: [2], p: [1, 3, 3, 4] }
  static homes = [[3, 2], [18, 19]]; static clip = 24; static speed = 4.6; static rate = .75; static skill = .5; static boom = ['#ffffff', '#c4b5fd', '#38bdf8', '#f472b6']; static far = 42; static fog = [40, 22, 74]; static ink = '#ffffff'; static rocket = true; static hop = true; static cheer = true
  static tex = blocks([(x, y, f) => f ? hex('#2dd4bf') : x === 0 || y === 0 ? hex('#7c74a8') : steel(x, y, f), (x, y, f) => f ? hex('#f472b6') : (x + y) % 8 < 3 ? hex('#ffd23f') : hex('#2b2740'), (x, y, f) => x === 3 || x === 4 ? hex('#7dd3fc') : steel(x, y, f), (x, y) => y > 2 && y < 6 ? hex('#ffb3d4') : hex('#8b5cf6')])
  static sky = sky('#120a2e', '#4b1d6b', (x, y, z) => { const d = Math.hypot(x - .7, y - .28, z - .65); if (d < .22) return d > .2 ? [255, 214, 170] : (y * 40 | 0) % 3 ? [236, 138, 110] : [214, 105, 96]; const l = Math.hypot(x, y, z), u = Math.floor(x / l * 80), v = Math.floor(y / l * 80), w = Math.floor(z / l * 80); return noise(u, v, w) > .993 ? [255, 255, 255] : null })
  static body = [s => figure('#ff4d6d', '#5a1a2b', '#f2d0b5', '#a31638', s, '#c4b5fd'), s => figure('#38bdf8', '#123a5a', '#f2d0b5', '#0e5a8a', s, '#c4b5fd')]
  static gun(c, k, flash, me, bob) { const x = 100 + bob, y = 70 + k * 7 + Math.abs(bob); c.fillStyle = '#2b2740'; c.beginPath(); c.moveTo(x - 6, y); c.lineTo(x + 8, y - 4); c.lineTo(x + 46, y + 20); c.lineTo(x + 46, y + 34); c.lineTo(x + 14, y + 34); c.fill(); c.fillStyle = '#6d64a0'; c.fillRect(x + 6, y + 2, 22, 5); c.fillStyle = flash ? '#fff' : COL[me]; c.beginPath(); c.arc(x - 1, y + 2, 5 + k * 5, 0, 7); c.fill(); c.fillStyle = '#fff'; c.beginPath(); c.arc(x - 1, y + 2, 2, 0, 7); c.fill() }
}
export const games3d = [Blocks, Dust, Arena]
