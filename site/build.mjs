// Turns content/*.md into dist/. `npm run build` does it once, `npm run dev` also serves it and rebuilds when you save.
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, watch, writeFileSync, existsSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, dirname, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
import { marked } from 'marked'

const here = dirname(fileURLToPath(import.meta.url)), at = (...p) => join(here, ...p), read = (...p) => readFileSync(at(...p), 'utf8')
const dev = process.argv.includes('--dev')
const esc = s => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
const slug = s => s.replace(/<[^>]+>|&[^;]+;|[^\w\s-]/g, '').trim().toLowerCase().replace(/\s+/g, '-')
marked.use({ renderer: {
  heading({ tokens, depth }) { const t = this.parser.parseInline(tokens); return `<h${depth} id="${slug(t)}">${t}</h${depth}>\n` },
  link({ href, tokens }) { return `<a href="${esc(href)}">${this.parser.parseInline(tokens)}</a>` },
  table(t) { const row = (c, tag) => `<tr>${c.map(c => `<${tag}>${this.parser.parseInline(c.tokens)}</${tag}>`).join('')}</tr>`; return `<div class="wrap"><table><thead>${row(t.header, 'th')}</thead><tbody>${t.rows.map(r => row(r, 'td')).join('')}</tbody></table></div>` },
} })

/** {{name}} on a line of its own is replaced by widgets/name.html, and {{note x}} by content/notes/x.md. */
function fill(html, page) {
  return html.replace(/(?:<p>)?\{\{([\w -]+)\}\}(?:<\/p>)?/g, (_, name) => {
    if (name === 'contents') return `<nav class="toc" aria-label="Contents">${[...page.matchAll(/<h2 id="([^"]+)">(.*?)<\/h2>/g)].filter(m => m[1] !== 'tldr').map(m => `<a href="#${m[1]}">${m[2]}</a>`).join('')}</nav>`
    if (name.startsWith('note ')) return marked.parse(read('content/notes', name.slice(5) + '.md'))
    if (!existsSync(at('widgets', name + '.html'))) throw new Error(`there's no widget called {{${name}}}. There are: ${readdirSync(at('widgets')).map(f => f.replace('.html', '')).join(', ')}, contents, note mac, note linux`)
    return fill(read('widgets', name + '.html'), page)
  })
}

/** The home page: each ## is a coloured band. Its ### parts become columns, or the steps of {{connect}}. */
function bands(md) {
  const parts = ['']; let code = false
  for (const l of md.split('\n')) { if (l.startsWith('```')) code = !code; if (!code && l.startsWith('## ')) parts.push(''); parts[parts.length - 1] += l + '\n' }
  const [hero, ...rest] = parts
  return `<section class="hero"><div class="in">${marked.parse(hero)}</div></section>` + rest.map(s => {
    const [intro, ...qa] = s.split(/^(?=### )/m), widgets = [...intro.matchAll(/^\{\{([\w -]+)\}\}$/gm)].map(m => m[1])
    return `<section class="band ${widgets.map(w => 'has-' + w).join(' ')}"><div class="in"><div class="txt">${marked.parse(intro.replace(/^\{\{.*\}\}$/gm, ''))}</div>${widgets.map(w => `{{${w}}}`).join('')}${qa.length ? `<div class="qa">${qa.map(q => `<div>${marked.parse(q)}</div>`).join('')}</div>` : ''}</div></section>`
  }).join('')
}

function build() {
  const layout = read('layout.html'), pages = []
  for (const f of readdirSync(at('content')).filter(f => f.endsWith('.md'))) {
    const name = f.slice(0, -3), m = read('content', f).match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/)
    if (!m) throw new Error(`content/${f} must start with a title and description between two --- lines`)
    const meta = Object.fromEntries(m[1].split('\n').map(l => { const i = l.indexOf(':'); return [l.slice(0, i).trim(), l.slice(i + 1).trim().replace(/^"(.*)"$/, '$1')] }))
    let body = name === 'home' ? bands(m[2]) : marked.parse(m[2])
    if (name !== 'home') { const h = body.match(/^\s*<h1.*?<\/h1>/s); body = `<section class="top"><div class="col">${h ? h[0] : ''}</div></section><article class="col">${h ? body.slice(h[0].length) : body}</article>` }
    body = fill(body, body)
    const path = name === 'home' ? '/' : '/' + name
    const values = { title: esc(meta.title), description: esc(meta.description), body, name, url: 'https://wanparty.bilbof.com' + path, preload: name === 'home' ? ['home', 'scene', 'state', 'voxel', 'games2d', 'games3d', 'app', 'terminal', 'download'].map(f => `<link rel="modulepreload" href="/${f}.js">`).join('') : '', head: meta.private ? read('widgets/_private-head.html') : '', dev: dev && !meta.private ? `<script>new EventSource('/_changes').onmessage=()=>location.reload()</script>` : '' }
    pages.push([name === 'home' ? 'index.html' : name + '.html', fill(layout, body).replace(/\$\[(\w+)\]/g, (_, k) => values[k])])
  }
  // Written only once everything has worked, so a typo never leaves half a site behind.
  rmSync(at('dist'), { recursive: true, force: true }); mkdirSync(at('dist'))
  cpSync(at('public'), at('dist'), { recursive: true, filter: f => !f.endsWith('.DS_Store') })
  for (const [f, html] of pages) writeFileSync(at('dist', f), html)
  console.log(`Built ${pages.length} pages in site/dist`)
}
build()

if (dev) {
  const open = new Set(), types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' }
  let t
  for (const d of ['content', 'widgets', 'public', '.']) watch(at(d), { recursive: d === 'content' }, (_, f) => {
    if (d === '.' && f !== 'layout.html') return
    clearTimeout(t); t = setTimeout(() => { try { build(); for (const r of open) r.write('data: x\n\n') } catch (e) { console.error('Not rebuilt: ' + e.message) } }, 80)
  })
  const redirects = Object.fromEntries(read('public/_redirects').trim().split('\n').map(l => l.split(/\s+/)))
  const port = +process.env.PORT || 4000
  createServer((q, r) => {
    const p = decodeURIComponent(q.url.split('?')[0])
    if (p === '/_changes') { r.writeHead(200, { 'content-type': 'text/event-stream' }); open.add(r); q.on('close', () => open.delete(r)); return }
    if (redirects[p]) { r.writeHead(302, { location: redirects[p] }); return r.end() }
    const f = normalize(p === '/' ? '/index.html' : extname(p) ? p : p + '.html'), ok = existsSync(at('dist', f))
    r.writeHead(ok ? 200 : 404, { 'content-type': types[extname(f)] ?? 'text/plain', 'cache-control': 'no-store' }); r.end(readFileSync(at('dist', ok ? f : '404.html')))
  }).listen(port, '127.0.0.1', () => console.log(`Open http://localhost:${port}. It reloads when you save. Ctrl-C to stop.`))
}
