// A tiny 3D engine for 160x100 screens: one ray per pixel through a grid of blocks, then the people.
export const W = 160, H = 100
const TAN = Math.tan(38 * Math.PI / 180), ASP = H / W
const rgb = (r, g, b) => (255 << 24 | (b < 0 ? 0 : b > 255 ? 255 : b) << 16 | (g < 0 ? 0 : g > 255 ? 255 : g) << 8 | (r < 0 ? 0 : r > 255 ? 255 : r)) >>> 0
export const hex = h => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)]
export const noise = (x, y = 0, z = 0) => { const s = Math.sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453; return s - Math.floor(s) }

/** Each kind of block is 4 faces (top, two sides, bottom) of 8x8 pixels, already shaded. */
export function blocks(defs) {
  const shade = [1, .82, .66, .5], out = [null]
  for (const d of defs) {
    const faces = shade.map((s, f) => { const t = new Uint8Array(64 * 3); for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) { const c = d(x, y, f); for (let i = 0; i < 3; i++) t[(y * 8 + x) * 3 + i] = Math.min(255, Math.max(0, c[i] * s)) } return t })
    out.push(faces)
  }
  return out
}
export const speck = (h, k = 26, seed = 1) => { const c = hex(h); return (x, y, f) => { const n = (noise(x + seed * 9, y + f * 11, seed) - .5) * k; return [c[0] + n, c[1] + n, c[2] + n] } }

export class World {
  constructor(nx, ny, nz) { this.nx = nx; this.ny = ny; this.nz = nz; this.d = new Uint8Array(nx * ny * nz) }
  i(x, y, z) { return (y * this.nz + z) * this.nx + x }
  in(x, y, z) { return x >= 0 && y >= 0 && z >= 0 && x < this.nx && y < this.ny && z < this.nz }
  get(x, y, z) { return this.in(x, y, z) ? this.d[this.i(x, y, z)] : 0 }
  set(x, y, z, v) { if (this.in(x, y, z)) this.d[this.i(x, y, z)] = v }
  top(x, z) { let y = this.ny - 1; while (y >= 0 && !this.get(Math.floor(x), y, Math.floor(z))) y--; return y }
  /** The first block along a line: where it is, which side was hit, and how far. */
  cast(ox, oy, oz, dx, dy, dz, max = 60) {
    let x = Math.floor(ox), y = Math.floor(oy), z = Math.floor(oz), face = 0, t = 0
    const sx = dx < 0 ? -1 : 1, sy = dy < 0 ? -1 : 1, sz = dz < 0 ? -1 : 1
    const ax = Math.abs(1 / dx), ay = Math.abs(1 / dy), az = Math.abs(1 / dz)
    let tx = (dx < 0 ? ox - x : x + 1 - ox) * ax, ty = (dy < 0 ? oy - y : y + 1 - oy) * ay, tz = (dz < 0 ? oz - z : z + 1 - oz) * az
    while (t < max) {
      if (tx < ty && tx < tz) { x += sx; t = tx; tx += ax; face = 0 } else if (ty < tz) { y += sy; t = ty; ty += ay; face = 1 } else { z += sz; t = tz; tz += az; face = 2 }
      const v = this.get(x, y, z)
      if (v) return { x, y, z, v, t, n: [face === 0 ? -sx : 0, face === 1 ? -sy : 0, face === 2 ? -sz : 0] }
    }
    return null
  }
}

export class View {
  constructor(ctx) { this.ctx = ctx; this.img = ctx.createImageData(W, H); this.px = new Uint32Array(this.img.data.buffer); this.z = new Float32Array(W * H) }
  aim(x, y, z, yaw, pitch) {
    const sy = Math.sin(yaw), cy = Math.cos(yaw), sp = Math.sin(pitch), cp = Math.cos(pitch)
    this.x = x; this.y = y; this.zz = z; this.f = [sy * cp, sp, cy * cp]; this.r = [cy, 0, -sy]; this.u = [-sy * sp, cp, -cy * sp]
  }
  ray(px, py) { const a = (px + .5) / W * 2 - 1, b = 1 - (py + .5) / H * 2, { f, r, u } = this; return [0, 1, 2].map(i => f[i] + r[i] * a * TAN + u[i] * b * TAN * ASP) }
  /** Where a point in the world lands on the screen, and how far away it is. */
  spot(x, y, z) {
    const dx = x - this.x, dy = y - this.y, dz = z - this.zz, { f, r, u } = this, d = dx * f[0] + dy * f[1] + dz * f[2]
    if (d < .1) return null
    return { x: ((dx * r[0] + dz * r[2]) / d / TAN + 1) / 2 * W, y: (1 - (dx * u[0] + dy * u[1] + dz * u[2]) / d / TAN / ASP) / 2 * H, d, s: W / 2 / TAN / d }
  }
  world(w, tex, sky, fog, far) {
    const { px, z: zb, f, r, u } = this, ox = this.x, oy = this.y, oz = this.zz, { nx, ny, nz, d } = w
    for (let j = 0, p = 0; j < H; j++) {
      const b = (1 - (j + .5) / H * 2) * TAN * ASP
      for (let i = 0; i < W; i++, p++) {
        const a = ((i + .5) / W * 2 - 1) * TAN, dx = f[0] + r[0] * a + u[0] * b, dy = f[1] + u[1] * b, dz = f[2] + r[2] * a + u[2] * b
        let x = Math.floor(ox), y = Math.floor(oy), z = Math.floor(oz), face = 0, t = 0, v = 0
        const sx = dx < 0 ? -1 : 1, sy = dy < 0 ? -1 : 1, sz = dz < 0 ? -1 : 1, ax = Math.abs(1 / dx), ay = Math.abs(1 / dy), az = Math.abs(1 / dz)
        let tx = (dx < 0 ? ox - x : x + 1 - ox) * ax, ty = (dy < 0 ? oy - y : y + 1 - oy) * ay, tz = (dz < 0 ? oz - z : z + 1 - oz) * az
        while (t < far) {
          if (tx < ty && tx < tz) { x += sx; t = tx; tx += ax; face = 0; if (x < 0 || x >= nx) break } else if (ty < tz) { y += sy; t = ty; ty += ay; face = 1; if (y < 0 || (y >= ny && sy > 0)) break } else { z += sz; t = tz; tz += az; face = 2; if (z < 0 || z >= nz) break }
          if (y < ny && y >= 0 && (v = d[(y * nz + z) * nx + x])) break
        }
        if (!v) { zb[p] = 1e9; px[p] = sky(dx, dy, dz); continue }
        zb[p] = t
        const hx = ox + dx * t, hy = oy + dy * t, hz = oz + dz * t
        let U, V, k
        if (face === 1) { U = hx - x; V = hz - z; k = sy < 0 ? 0 : 3 } else if (face === 0) { U = hz - z; V = 1 - (hy - y); k = 1 } else { U = hx - x; V = 1 - (hy - y); k = 2 }
        const q = ((V * 8 & 7) * 8 + (U * 8 & 7)) * 3, c = tex[v][k], m = Math.min(1, (t / far) ** 2), n = 1 - m
        px[p] = (255 << 24 | (c[q + 2] * n + fog[2] * m) << 16 | (c[q + 1] * n + fog[1] * m) << 8 | (c[q] * n + fog[0] * m)) >>> 0
      }
    }
  }
  /** A person made of boxes: [x0,y0,z0, x1,y1,z1, colour], standing at x,y,z and facing yaw. */
  person(x, y, z, yaw, boxes, flash = 0) {
    const c = this.spot(x, y + .9, z); if (!c || c.d < .3) return
    const R = 1.5 * c.s, x0 = Math.max(0, c.x - R | 0), x1 = Math.min(W, c.x + R | 0), y0 = Math.max(0, c.y - R | 0), y1 = Math.min(H, c.y + R | 0)
    const s = Math.sin(yaw), k = Math.cos(yaw), lx = this.x - x, lz = this.zz - z, ox = lx * k - lz * s, oz = lx * s + lz * k, oy = this.y - y
    for (let j = y0; j < y1; j++) for (let i = x0; i < x1; i++) {
      const a = ((i + .5) / W * 2 - 1) * TAN, b = (1 - (j + .5) / H * 2) * TAN * ASP, { f, r, u } = this
      const gx = f[0] + r[0] * a + u[0] * b, dy = f[1] + u[1] * b, gz = f[2] + r[2] * a + u[2] * b, dx = gx * k - gz * s, dz = gx * s + gz * k
      let best = this.z[j * W + i], col = null, sh = 1
      for (const q of boxes) {
        const ax = (q[0] - ox) / dx, bx = (q[3] - ox) / dx, ay = (q[1] - oy) / dy, by = (q[4] - oy) / dy, az = (q[2] - oz) / dz, bz = (q[5] - oz) / dz
        const nx = Math.min(ax, bx), ny = Math.min(ay, by), nz = Math.min(az, bz), t = Math.max(nx, ny, nz)
        if (t > .05 && t < best && t <= Math.min(Math.max(ax, bx), Math.max(ay, by), Math.max(az, bz))) { best = t; col = q[6]; sh = t === ny ? 1.1 : t === nx ? .72 : .92 }
      }
      if (col) { this.z[j * W + i] = best; const g = flash * 150; this.px[j * W + i] = rgb(col[0] * sh + g, col[1] * sh + g, col[2] * sh + g) }
    }
  }
  /** A glowing ball, hidden by whatever is in front of it. */
  ball(x, y, z, r, c, soft = 1) {
    const s = this.spot(x, y, z); if (!s) return
    const R = Math.max(.7, r * s.s)
    for (let j = Math.max(0, s.y - R | 0); j <= Math.min(H - 1, s.y + R); j++) for (let i = Math.max(0, s.x - R | 0); i <= Math.min(W - 1, s.x + R); i++) {
      const q = Math.hypot(i + .5 - s.x, j + .5 - s.y) / R, p = j * W + i
      if (q > 1 || this.z[p] < s.d) continue
      const a = Math.min(1, (1 - q) * 2.2) * soft, o = this.px[p]
      this.px[p] = rgb((o & 255) * (1 - a) + c[0] * a + 90 * a * (1 - q), (o >> 8 & 255) * (1 - a) + c[1] * a + 90 * a * (1 - q), (o >> 16 & 255) * (1 - a) + c[2] * a + 90 * a * (1 - q))
    }
  }
  show() { this.ctx.putImageData(this.img, 0, 0) }
}
export const sky = (top, low, extra) => { const a = hex(top), b = hex(low); return (dx, dy, dz) => { const e = extra && extra(dx, dy, dz); if (e) return rgb(...e); const m = Math.min(1, Math.max(0, dy * 1.6)), n = 1 - m; return rgb(a[0] * m + b[0] * n, a[1] * m + b[1] * n, a[2] * m + b[2] * n) } }

export function figure(shirt, legs, skin = '#e0ac86', hat, step = 0, tool) {
  const s = hex(shirt), l = hex(legs), k = hex(skin), w = Math.sin(step) * .22
  return [[-.25, 0, -.12 + w, -.02, .75, .12 + w, l], [.02, 0, -.12 - w, .25, .75, .12 - w, l], [-.27, .75, -.15, .27, 1.38, .15, s], [-.42, .8, -.12 - w, -.27, 1.38, .12 - w, s], [.27, 1.05, -.05, .42, 1.38, .5, s],
    [-.22, 1.38, -.22, .22, 1.82, .22, k], [-.24, hat ? 1.62 : 1.72, -.24, .24, 1.88, .24, hex(hat ?? '#3b2a20')], [-.14, 1.56, .2, -.05, 1.63, .24, hex('#1b1725')], [.05, 1.56, .2, .14, 1.63, .24, hex('#1b1725')], ...(tool ? [[.3, 1.15, .4, .4, 1.27, 1.0, hex(tool)]] : [])]
}

// ---- writing in 3x5 pixels ----
const GL = { A: 25755, B: 65656, C: 34443, D: 65556, E: 74647, F: 74644, G: 34553, H: 55755, I: 72227, J: 11152, K: 55655, L: 44447, M: 57755, N: 65555, O: 75557, P: 65644, Q: 25563, R: 65655, S: 34216, T: 72222, U: 55557, V: 55552, W: 55775, X: 55255, Y: 55222, Z: 71247, 0: 75557, 1: 26227, 2: 61247, 3: 61216, 4: 55711, 5: 74616, 6: 34757, 7: 71122, 8: 75757, 9: 75716, '!': 22202, '+': '02720', '-': '00700', '>': 42124, ':': '02020', '%': 51245, '.': '00002', '/': 11244, $: 36236, "'": 22000 }
export function text(ctx, s, x, y, color = '#fff', size = 1, shadow = '#0008', center) {
  s = String(s).toUpperCase(); if (center) x = Math.round(x - s.length * 2 * size)
  const put = (ox, oy, c) => { ctx.fillStyle = c; let X = x + ox; for (const ch of s) { const g = GL[ch]; if (g !== undefined) String(g).split('').forEach((r, j) => { for (let b = 0; b < 3; b++) if (r & (4 >> b)) ctx.fillRect(X + b * size, y + oy + j * size, size, size) }); X += 4 * size } }
  if (shadow) put(size, size, shadow); put(0, 0, color)
}
