// One made-up party that everything on the page shares: the screens, the app, the question and the terminal.
import { games3d } from './games3d.js'
import { games2d } from './games2d.js'
export const games = [games2d[0], games3d[0], games2d[2], games3d[1], games2d[1], games3d[2]]
const hooks = new Set()
export const on = f => { hooks.add(f); f() }
export const changed = () => hooks.forEach(f => f())
const path = g => `/Applications/${g.title}.app`
export const S = {
  inside: 'friday', me: 'alex', ip: '198.18.94.136', since: Date.now() - 4200e3, game: games[Math.random() * games.length | 0], asking: false, sent: 4.3e6, got: 6.2e6, blocked: 15, log: [],
  answers: {}, server: false,
  parties: [{ name: 'friday', people: ['sam', 'mia', 'jo'] }, { name: 'lunch', people: ['sam'] }],
  friends: { sam: { key: 'ae58ff8833', ip: '198.19.20.14', ms: 176, direct: true, here: true }, mia: { key: '1f0c77ab92', ip: '198.18.61.3', ms: 290, here: true }, jo: { key: 'c94be1d07a', ip: '198.19.93.217' } },
  get allowed() { return this.answers[this.game.app] ?? true }, get party() { return this.parties.find(p => p.name === this.inside) },
  /** Does the left computer let this game through to sam right now? */
  get open() { return !!this.party?.people.includes('sam') && this.allowed && !this.asking },
  samOpen: true, path: null,
}
S.path = (g = S.game) => path(g)
export const log = (text, party = S.inside ?? '') => { S.log.unshift({ at: new Date(), text, party }); S.log.length = Math.min(S.log.length, 60) }
export const act = {
  allow(ok) { S.answers[S.game.app] = ok; S.asking = false; log(`You ${ok ? 'allowed' : 'blocked'} ${S.game.app} (${path(S.game)})`); changed() },
  again() { delete S.answers[S.game.app]; S.asking = true; log(`You took back your answer about ${S.game.app}`); changed() },
  server(ok) { S.server = ok; log(`You ${ok ? 'allowed' : 'blocked'} webserver (/usr/local/bin/webserver)`); changed() },
  leave() { if (!S.inside) return; log('You left'); S.inside = null; changed() },
  join(n) { if (!S.parties.some(p => p.name === n)) return; S.inside = n; S.since = Date.now(); log('You joined'); for (const f of S.party.people) if (S.friends[f].here) log(`${f} is here`); changed() },
  create(n) { n = n.toLowerCase().replace(/[^a-z0-9-]/g, '').slice(0, 20); if (!n || S.parties.some(p => p.name === n)) return; S.parties.push({ name: n, people: [] }); S.inside = n; S.since = Date.now(); log('You created the party'); changed(); return n },
  remove(f, party) { for (const p of S.parties) if (!party || p.name === party) p.people = p.people.filter(x => x !== f); log(`You removed ${f}`, party ?? ''); changed() },
  sam(ok) { S.samOpen = ok; changed() },
  play(g) { S.game = g; S.asking = false; changed() },
}
log('You joined'); log('sam is here'); log('mia is here')
