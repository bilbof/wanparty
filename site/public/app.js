// The Mac app, near enough. The real one is SwiftUI: mac/Window.swift and mac/Panel.swift.
import { S, act, log, on, changed } from './state.js'
import { meters, mirror, watch, run } from './scene.js'
const root = document.querySelector('#desktop')
const I = d => `<svg viewBox="0 0 24 24" class="i" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${d}</g></svg>`
const icon = { Overview: I('<path d="M2 12h4l3-8 5 16 3-8h5"/>'), Parties: I('<path d="M4 20 9 7l8 8zM14 4v2M19 9h2M17 5l2-2"/>'), Friends: I('<circle cx="9" cy="8" r="3.4"/><path d="M2.5 19c.6-4 3-5.5 6.500-5.500s5.900 1.500 6.500 5.500M16 5a3.200 3.200 0 0 1 0 6.200M18 14c2 .6 3.200 2.200 3.500 5"/>'), Activity: I('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 9.500h10M7 14.500h7"/>'), General: I('<circle cx="12" cy="12" r="3.200"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.100 2.100M16.300 16.300l2.100 2.100M18.400 5.600l-2.100 2.100M7.700 16.300l-2.100 2.100"/>'), Debug: I('<path d="M5 4v5a4 4 0 0 0 8 0V4M9 13v2a5 5 0 0 0 10 0v-2"/><circle cx="19" cy="10.500" r="2.200"/>'), About: I('<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 7.800v.1"/>'), add: I('<circle cx="10" cy="8" r="3.600"/><path d="M3 20c.6-4.500 3.300-6 7-6M18 14v6M15 17h6"/>'), laptop: I('<rect x="5" y="5" width="14" height="10" rx="1.500"/><path d="M2 19h20"/>') }
const mb = n => n < 1e6 ? Math.round(n / 1e3) + ' KB' : (n / 1e6).toFixed(1) + ' MB', port = '<svg class="port" aria-hidden="true"><use href="#port"/></svg>'
const ui = { at: 'Overview', panel: false, said: '', pick: null, naming: false, checks: 0, set: { dock: false, login: true, updates: true, helper: false } }
const hist = { ms: [], io: [] }

const btn = (a, t, cls = '', more = '') => `<button class="mb ${cls}" data-a="${a}" ${more}>${t}</button>`
const sw = (a, ok, label) => `<button class="sw" role="switch" aria-checked="${!!ok}" aria-label="${label}" data-a="${a}"></button>`
const card = (t, rows) => `<div class="card">${t ? `<h4>${t}</h4>` : ''}<div>${rows}</div></div>`
const row = (t, d, r = '') => `<div class="r"><div><b>${t}</b>${d ? `<small>${d}</small>` : ''}</div>${r}</div>`
const here = f => S.friends[f].here, dot = f => `<i class="dot ${here(f) ? S.friends[f].direct ? 'ok' : 'slow' : ''}"></i>`
const time = () => { const s = (Date.now() - S.since) / 1000 | 0; return s < 60 ? s + ' s' : s < 3600 ? (s / 60 | 0) + ' min' : `${s / 3600 | 0} h ${s % 3600 / 60 | 0} min` }
const ms = f => here(f) ? `<span data-ms="${f}">${S.friends[f].ms} ms</span>` : 'Not here'
const question = () => S.asking ? `<div class="sunny"><b>${S.game.app} wants to use the network</b><small>Port: ${S.game.port}<br>With: everyone in '${S.inside}'<br>Program: ${S.path()}</small><small>If you allow it, they can reach any port this program opens, and nothing else on your computer.</small><div>${btn('no', "Don't Allow")} ${btn('yes', 'Allow')}</div></div>` : ''
const invite = () => btn('invite', icon.add + (ui.said || 'Copy an invite'))

const pages = {
  Overview() {
    const p = S.party
    if (!p) return `<div class="out"><svg class="big" aria-hidden="true"><use href="#port"/></svg><b>You're not in a party</b><p>Nothing is connected. Join one to see who's here and how fast the connection is.</p><div>${btn('join:friday', 'Join friday', 'blue')} ${btn('new', 'New party...')}</div>${naming()}</div>`
    const n = p.people, h = n.filter(here)
    return question() + (n.length ? `<div class="bar">${invite()}${btn('leave', 'Leave ' + p.name)}</div>` : `<div class="sunny"><b>Your party is ready. Invite a friend!</b><small>Send them the message, and stay in the party until they've joined.</small><div>${btn('invite', ui.said || 'Copy an invite', 'blue')}</div></div><div class="bar"><span></span>${btn('leave', 'Leave ' + p.name)}</div>`) +
      `<div class="facts"><div><b>${p.name}</b><small>for <span data-v="time">${time()}</span></small></div><div><b>${h.length} of ${n.length}</b><small>friends here</small></div><div><b data-v="got">${mb(S.got)}</b><small>received</small></div><div><b data-v="sent">${mb(S.sent)}</b><small>sent</small></div><div><b data-v="blocked">${S.blocked}</b><small>packets blocked</small></div></div>
<div class="charts">${card('Delay', '<svg class="chart" data-chart="ms" viewBox="0 0 240 110" role="img" aria-label="Delay over the last minute"></svg>')}${card('Traffic', '<svg class="chart" data-chart="io" viewBox="0 0 240 110" role="img" aria-label="Traffic over the last minute"></svg>')}</div>` +
      card('People', n.length ? n.map(f => row(f, here(f) ? (S.friends[f].direct ? 'Direct. 0.4% lost' : 'Through a relay, so slower. 1.0% lost') : S.friends[f].ip, `<span class="dim">${ms(f)}</span>${dot(f)}`)).join('') : row('Nobody else yet.'))
  },
  Parties() {
    const p = S.parties.find(p => p.name === ui.pick) ?? S.party ?? S.parties[0], live = p.name === S.inside
    return `<div class="bar"><label>Party <select data-a="pick">${S.parties.map(q => `<option ${q === p ? 'selected' : ''}>${q.name}</option>`).join('')}</select></label>${btn('new', 'New party...', '', S.inside ? 'disabled title="Leave the party you\'re in first"' : '')}</div>${naming()}<div class="bar">${live ? '<span class="live">You\'re in it now</span>' + btn('leave', 'Leave ' + p.name) : btn('join:' + p.name, 'Join', 'blue', S.inside ? 'disabled title="Leave the party you\'re in first"' : '')}</div>` +
      card('Members', p.people.map(f => row(f, 'Key ' + S.friends[f].key, btn(`remove:${f}:${p.name}`, 'Remove...'))).join('') || row('Just you.')) + card('Apps', apps(true)) + `<small>Everyone in ${p.name} can reach an allowed app, on any port it opens. Nothing else on this Mac can be reached.</small>`
  },
  Friends() { const f = Object.keys(S.friends).filter(f => S.parties.some(p => p.people.includes(f))); return card('', f.map(f => row(f, `In ${S.parties.filter(p => p.people.includes(f)).map(p => p.name).join(', ')}. Key ${S.friends[f].key}`, btn('remove:' + f, 'Remove...'))).join('') || row('People appear here once you\'ve been in a party together.')) + '<small>A key identifies someone\'s computer, so nobody can pose as them.</small>' },
  Activity() { return '<small>Kept on this Mac only.</small>' + card('', S.log.slice(0, 14).map(e => row(e.text, '', `<small class="dim">${e.at.toLocaleTimeString()}<br>${e.party}</small>`)).join('')) },
  General() { const s = ui.set; return card('', row('Your name', 'Username that others see', `<span class="dim">${S.me}</span>`) + row('Always show in Dock', 'When off, WAN Party is in the Dock only while this window is open', sw('set:dock', s.dock, 'Always show in Dock')) + row('Open at login', "Opens the app. This won't auto-join a party", sw('set:login', s.login, 'Open at login'))) + card('Updates', row('Check for updates', 'Once a day. Asks wanparty.bilbof.com for the newest version number, and sends nothing about you', sw('set:updates', s.updates, 'Check for updates'))) + card('Password', row('Join without my password', "Installs a small helper, so macOS asks only this once. The helper can only add WAN Party's network.", sw('set:helper', s.helper, 'Join without my password'))) },
  Debug() { const c = [['Relay', 'Reachable, so friends can find you'], ['Virtual network', S.inside ? 'Games are routed to your party' : 'Nothing in the way'], [S.game.app, !S.inside ? "You're not in a party" : S.allowed && !S.asking ? 'Allowed, and talking to sam' : 'Blocked by you. Allow it if sam looks frozen', !S.open]]; return `<div class="bar">${btn('check', ui.checks === 1 ? 'Checking...' : 'Run checks')}</div>` + (ui.checks === 2 ? card('Checks', c.map(([t, d, bad]) => row(t, d, bad ? '<b class="warn">!</b>' : '<b class="fine">✓</b>')).join('')) : '') + card('Connections', S.party?.people.map(f => row(f, '', `<span class="dim">${ms(f)}</span>${dot(f)}`)).join('') || row('Freezes and route changes will be listed here.')) },
  About() { return `<div class="about"><span class="logo2"><svg aria-hidden="true"><use href="#port"/></svg></span><div><b>WAN Party</b><small>LAN games with friends, over the internet.</small></div></div>` + card('What it does', row('Straight between friends', 'Traffic is encrypted end to end. Public servers enable user discovery and relay traffic if a direct route is impossible (rare).') + row('Closed by default', 'Only apps you allow can be reached by people in the party, and only while the party is active.') + row('No account, no analytics', 'WAN Party has no server of its own. Relays and lookup are run by n0, the makers of iroh.')) },
}
const naming = () => ui.naming ? `<form class="naming" data-form><label>Party name <input name="n" maxlength="20" autocomplete="off" placeholder="saturday"></label>${btn('', 'Create', 'blue', 'type="submit"')}</form>` : ''
const apps = long => row(S.game.app, long ? S.path() : '', `<small class="dim">${long ? '' : S.game.port}</small>${long ? btn('again', 'Ask again') : ''}${sw('app', S.allowed && !S.asking, 'Allow ' + S.game.app)}`) + row('webserver', long ? '/usr/local/bin/webserver' : '', sw('server', S.server, 'Allow webserver'))

function panel() {
  const p = S.party
  return `<div class="ph"><span class="logo2 s"><svg aria-hidden="true"><use href="#port"/></svg></span><div><b>${p?.name ?? 'WAN Party'}</b><small>${p ? p.people.some(here) ? `Connected with ${p.people.filter(here).length} of ${p.people.length}` : 'Connected, nobody else here' : 'Not connected'}</small></div>${p ? btn('leave', 'Leave') : ''}</div><hr>` + (p ? question() + `<div class="l">${icon.laptop}${S.me} (you)<span class="dim">${S.ip}</span></div><h5>People</h5>${p.people.map(f => `<div class="l">${dot(f)}${f}<span class="dim">${ms(f)}</span></div>`).join('')}<button class="l" data-a="invite">${icon.add}${ui.said || 'Copy an invite'}</button><hr><h5>Apps</h5><div class="apps">${apps()}</div>` : `<h5>Your parties</h5>${S.parties.map(q => `<div class="l"><div><b>${q.name}</b><small>${q.people.join(', ') || 'just you'}</small></div><span>${btn('join:' + q.name, 'Join')}</span></div>`).join('')}`) + `<hr><button class="l" data-a="open">Settings...<span class="dim">⌘,</span></button>`
}

root.innerHTML = `<div class="menubar"><b>WAN Party</b><span>File</span><span>Edit</span><span class="sp"></span><button data-a="panel" aria-label="WAN Party menu" aria-expanded="false">${port}</button><span data-v="clock"></span></div>
<div class="win game" data-win><div class="tb"><i></i><i></i><i></i><b data-v="game"></b></div><canvas width="160" height="100" tabindex="0" role="img" aria-label="The game on your screen"></canvas></div>
<div class="win main" data-win><div class="tb"><i></i><i></i><i></i></div><div class="body"><div class="side" role="group" aria-label="Sections"></div><div class="page" tabindex="0"></div></div></div><div class="panel" hidden></div>`
const q = s => root.querySelector(s), live = (k, v) => root.querySelectorAll(`[data-v="${k}"]`).forEach(e => { if (e.textContent !== String(v)) e.textContent = v })
function draw() {
  const f = document.activeElement, key = root.contains(f) && f.dataset.a, zone = key && f.closest('.panel') ? '.panel' : '.main'
  q('.side').innerHTML = Object.keys(pages).map(k => `<button data-a="go:${k}" aria-pressed="${ui.at === k}">${icon[k]}<span>${k}</span></button>`).join('')
  q('.page').innerHTML = `<h3>${ui.at}</h3>` + pages[ui.at](); q('.panel').hidden = !ui.panel; q('[data-a=panel]').setAttribute('aria-expanded', ui.panel); q('.menubar .port').classList.toggle('ask', S.asking); if (ui.panel) q('.panel').innerHTML = panel()
  live('game', S.game.title); charts(); if (key) q(`${zone} [data-a="${CSS.escape(key)}"]`)?.focus({ preventScroll: true })
}
function charts() {
  for (const e of root.querySelectorAll('[data-chart]')) {
    const k = e.dataset.chart, d = hist[k], top = k === 'ms' ? 300 : Math.max(4, ...d.flat().filter(v => v != null)) * 1.25, names = k === 'ms' ? ['sam', 'mia'] : ['Received', 'Sent'], col = k === 'ms' ? ['#3b82f6', '#22c55e'] : ['#3b82f6', '#f59e42']
    const line = i => { let s = '', up = true; d.forEach((v, x) => { if (v[i] == null) { up = true; return } s += `${up ? 'M' : 'L'}${4 + x * 5} ${84 - v[i] / top * 74}`; up = false }); return s }
    e.innerHTML = [0, .5, 1].map(v => `<path d="M4 ${84 - v * 74}H204" stroke="#0002"/><text x="210" y="${88 - v * 74}">${k === 'ms' ? top * v : (top * v).toFixed(top < 10 ? 1 : 0)}</text>`).join('') + [0, 1].map(i => `<path d="${line(i)}" fill="none" stroke="${col[i]}" stroke-width="2" stroke-linejoin="round"/><circle cx="${9 + i * 62}" cy="102" r="3.5" fill="${col[i]}"/><text x="${16 + i * 62}" y="106">${names[i]}</text>`).join('') + `<text x="236" y="106" text-anchor="end">${k === 'ms' ? 'ms' : 'KB/s'}</text>`
  }
}
function second() {
  live('clock', new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })); if (run.paused && hist.ms.length) return
  const p = S.party?.people ?? []; for (const [f, b] of [['sam', 176], ['mia', 290]]) S.friends[f].ms = Math.round(b + Math.sin(Date.now() / 4100 + b) * 6 + Math.random() * 5)
  hist.ms.push(['sam', 'mia'].map(f => p.includes(f) ? S.friends[f].ms : null)); hist.io.push([meters.got / 1e3, meters.sent / 1e3]); meters.got = meters.sent = 0; for (const h of Object.values(hist)) if (h.length > 41) h.shift()
  live('time', time()); live('got', mb(S.got)); live('sent', mb(S.sent)); live('blocked', S.blocked); for (const f of ['sam', 'mia']) root.querySelectorAll(`[data-ms=${f}]`).forEach(e => e.textContent = S.friends[f].ms + ' ms'); charts()
}
for (let i = 0; i < 41; i++) { hist.ms.push([176 + Math.sin(i / 4) * 5, 290 + Math.sin(i / 5) * 5]); hist.io.push([1 + Math.sin(i / 4) * .25, .9 + Math.cos(i / 5) * .2]) }

const todo = {
  go: k => ui.at = k, panel: () => ui.panel = !ui.panel, open: () => { ui.at = 'General'; ui.panel = false }, leave: act.leave, join: act.join, new: () => ui.naming = !ui.naming, yes: () => act.allow(true), no: () => act.allow(false), again: () => S.inside && act.again(), app: () => act.allow(!(S.allowed && !S.asking)), server: () => act.server(!S.server), remove: (f, p) => act.remove(f, p), set: k => ui.set[k] = !ui.set[k],
  check() { ui.checks = 1; setTimeout(() => { ui.checks = 2; draw() }, 900) },
  invite() { ui.said = 'Copied'; log('You made an invite'); const at = S.inside; setTimeout(() => { ui.said = ''; const p = S.party; if (p && p.name === at && !p.people.includes('sam')) { p.people.push('sam'); log('sam used your invite and is now in the party'); log('sam is here'); changed() } draw() }, 2200) },
}
root.addEventListener('click', e => { const b = e.target.closest('button[data-a]'); if (!b) { if (!e.target.closest('.panel') && ui.panel) { ui.panel = false; draw() } return } const [a, ...v] = b.dataset.a.split(':'); if (!todo[a]) return; todo[a](...v); if (a === 'join' || a === 'leave') ui.naming = false; draw(); if (a === 'new' && ui.naming) q('.naming input')?.focus() })
root.addEventListener('change', e => { if (e.target.dataset.a === 'pick') { ui.pick = e.target.value; draw() } })
root.addEventListener('submit', e => { e.preventDefault(); const n = act.create(new FormData(e.target).get('n')); if (n) { ui.naming = false; ui.pick = n; ui.at = 'Overview'; draw() } })
root.addEventListener('keydown', e => { if (e.key === 'Escape' && ui.panel) { ui.panel = false; draw(); q('[data-a=panel]').focus() } })
// Windows move by their title bars, and the one you touch comes to the front.
let z = 3
for (const w of root.querySelectorAll('[data-win]')) {
  w.addEventListener('pointerdown', () => w.style.zIndex = ++z)
  w.querySelector('.tb').addEventListener('pointerdown', e => { if (innerWidth < 900) return; const r = w.getBoundingClientRect(), R = root.getBoundingClientRect(), dx = e.clientX - r.left, dy = e.clientY - r.top, t = e.currentTarget; t.setPointerCapture(e.pointerId)
    const move = e => { w.style.right = 'auto'; w.style.bottom = 'auto'; w.style.left = Math.max(60 - r.width, Math.min(R.width - 60, e.clientX - R.left - dx)) + 'px'; w.style.top = Math.max(30, Math.min(R.height - 40, e.clientY - R.top - dy)) + 'px' }
    t.addEventListener('pointermove', move); t.addEventListener('lostpointercapture', () => t.removeEventListener('pointermove', move), { once: true }) })
}
on(draw); second(); setInterval(second, 1000); mirror(q('canvas')); watch(root)
