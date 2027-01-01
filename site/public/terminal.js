// The `wanparty` command, pretending. Output follows src/main.rs and src/party.rs.
import { S, act, games } from './state.js'
const root = document.querySelector('#term'), out = root.querySelector('.out'), input = root.querySelector('input')
const pad = (s, n) => String(s).padEnd(n), past = []; let back = 0
const apps = () => ['Apps', `  ${pad(S.allowed && !S.asking ? 'allowed' : 'blocked', 8)} ${S.game.app}`, `           ${S.path()}`, `           using ${S.game.port}`, `  ${pad(S.server ? 'allowed' : 'blocked', 8)} webserver`, '           /usr/local/bin/webserver', '           not running, or not using the network']
const cmd = {
  help: () => ['Try these:', '', '  wanparty status', '  wanparty party', '  wanparty party create NAME', '  wanparty join NAME', '  wanparty leave', '  wanparty friend', '  wanparty app', `  wanparty app block ${S.game.app}`, `  wanparty app allow ${S.game.app}`, '  wanparty log', '  wanparty check', '  play GAME', '  clear'],
  status() { if (!S.party) return ["You're not in a party. Nothing is connected.", '', 'Go into one:  wanparty join NAME', 'Your parties: wanparty party']; return [`Party: ${S.inside}`, '', `  ${pad(S.me, 14)} ${pad(S.ip, 16)} you`, ...S.party.people.map(f => { const q = S.friends[f]; return `  ${pad(f, 14)} ${pad(q.ip, 16)} ${q.here ? `${q.direct ? 'direct' : 'relayed (slow, still looking for a direct route)'}, ${q.ms} ms` : 'not here'}` }), '', ...apps(), '', `Blocked: ${S.blocked} packets`] },
  party(a, n) { if (a === 'create') { if (S.inside) return [`Error: you're in '${S.inside}'. Leave it first with: wanparty leave`]; const m = act.create(n ?? ''); return m ? [`You're in '${m}'. Your address in games is ${S.ip}.`, '', "To add someone, send them this. It works once, while you're in the party:", '', '  wanparty join wanparty1ejvt...'] : ['Error: give it a new name, such as: wanparty party create saturday'] } return S.parties.map(p => `${pad(p.name, 14)} ${p.people.join(', ') || 'just you'}${p.name === S.inside ? "   (you're in it now)" : ''}`) },
  join(n) { if (S.inside) return [`Error: you're in '${S.inside}'. Leave it first with: wanparty leave`]; if (!S.parties.some(p => p.name === n)) return [`Error: no party called '${n ?? ''}'. Yours are: ${S.parties.map(p => p.name).join(', ')}`]; act.join(n); return [`You're in '${n}'. Your address in games is ${S.ip}.`, ...S.party.people.filter(f => S.friends[f].here).map(f => `${f} is here`)] },
  leave() { const n = S.inside; act.leave(); return n ? [`You left '${n}'. To go back: wanparty join ${n}`] : ["You're not in a party."] },
  friend: () => Object.keys(S.friends).map(f => { const p = S.parties.filter(p => p.people.includes(f)).map(p => p.name); return `${pad(f, 14)} ${S.friends[f].key}   ${p.length ? 'in ' + p.join(', ') : 'in none of your parties'}` }),
  app(a, n) { if (a !== 'allow' && a !== 'block') return apps(); const ok = a === 'allow'; if (n === S.game.app) act.allow(ok); else if (n === 'webserver') act.server(ok); else return [`Error: no app called '${n ?? ''}' here`]; return [`${ok ? 'Allowed' : 'Blocked'} ${n} in '${S.inside ?? 'friday'}'.`, n === S.game.app ? ok ? "  sam's moving again. Scroll up and look." : '  sam just froze. Scroll up and look.' : ''] },
  log: () => S.log.slice(0, 12).reverse().map(e => `${e.at.toLocaleTimeString()}  ${pad(e.party, 10)} ${e.text}`),
  check: () => ['ok    Relay                 reachable, so friends can find you', 'ok    Virtual network       nothing in the way'],
  update: () => ['You have the newest version.'],
}
Object.assign(cmd, { parties: cmd.party, friends: cmd.friend, apps: cmd.app })
function go(line) {
  line = line.trim(); if (!line) return; past.push(line); back = past.length
  const w = line.split(/\s+/); let r
  if (w[0] === 'clear') { out.textContent = ''; return }
  if (w[0] === 'play') { const g = games.find(g => g.app === w.slice(1).join('').toLowerCase() || g.title.toLowerCase() === w.slice(1).join(' ').toLowerCase()); if (g) act.play(g); r = g ? [`Starting ${g.title} on both screens.`] : ['Games: ' + games.map(g => g.app).join(', ')] }
  else if (w[0] === 'sudo') r = ["Not here. The real one only needs it to add the network interface."]
  else if (w[0] === 'help') r = cmd.help()
  else if (w[0] !== 'wanparty') r = [`${w[0]}: command not found. Type help.`]
  else { const c = w[1] ?? 'status'; r = Object.hasOwn(cmd, c) ? cmd[c](...w.slice(2)) : [`error: unrecognized subcommand '${c}'`, '', 'Type help to see what there is.'] }
  const p = document.createElement('p'); p.className = 'typed'; p.textContent = '$ ' + line; const t = document.createElement('pre'); t.textContent = r.join('\n'); out.append(p, t); out.scrollTop = out.scrollHeight
}
root.querySelector('form').addEventListener('submit', e => { e.preventDefault(); go(input.value); input.value = '' })
input.addEventListener('keydown', e => { if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); back = Math.max(0, Math.min(past.length, back + (e.key === 'ArrowUp' ? -1 : 1))); input.value = past[back] ?? '' } })
out.addEventListener('click', () => { if (!String(getSelection())) input.focus({ preventScroll: true }) })
root.querySelector('.try').innerHTML = ['status', 'app block', 'app allow', 'log'].map(c => `<button>wanparty ${c}</button>`).join('')
root.querySelector('.try').onclick = e => { const b = e.target.closest('button'); if (b) go(b.textContent + (/block|allow/.test(b.textContent) ? ' ' + S.game.app : '')) }
go('wanparty status'); past.length = 0; back = 0
