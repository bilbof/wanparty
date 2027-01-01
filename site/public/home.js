// The "From a code to a party" animation, and the question you can answer.
import './scene.js'
import { S, act, on } from './state.js'
import './app.js'
import './terminal.js'
const $ = q => document.querySelector(q), still = matchMedia('(prefers-reduced-motion:reduce)').matches
if ($('#net')) {
  const dots = (p, k, c, t) => Array.from({ length: k }, (_, i) => `<circle class="mv" r="7" fill="${c[i % c.length]}" style="offset-path:path('${p[i % p.length]}');animation-duration:${t}s;animation-delay:${-i * t / k}s"/>`).join(''), two = ['#ffc82c', '#38bdf8']
  $('#p2').innerHTML = dots(['M150 190Q210 60 420 60', 'M750 190Q690 60 480 60'], 6, two, 2); $('#p3').innerHTML = dots(['M170 230H450', 'M730 230H450'], 6, two, 1.6); $('#p4').innerHTML = dots(['M170 230H730', 'M730 230H170'], 10, two, 2)
  // Each ### under this heading in content/home.md is a step.
  const box = $('.has-connect .qa'), steps = [...box.children].map(d => [d.querySelector('h3').textContent, [...d.querySelectorAll('p')].map(p => p.innerHTML).join('<br>')]); box.remove()
  $('#steps').innerHTML = steps.map((s, i) => `<button data-i="${i + 1}"><small>${i + 1}</small></button>`).join(''); document.querySelectorAll('#steps button').forEach((b, i) => b.append(steps[i][0]))
  let at = 1, auto = !still, seen = false; const go = i => { at = i; $('#net').dataset.s = i; $('#cap').innerHTML = steps[i - 1][1]; document.querySelectorAll('#steps button').forEach(b => b.setAttribute('aria-pressed', b.dataset.i == i)) }; go(1)
  $('#steps').onclick = e => { const b = e.target.closest('button'); if (b) { auto = false; go(+b.dataset.i) } }
  new IntersectionObserver(e => seen = e[0].isIntersecting).observe($('#net')); setInterval(() => { if (auto && seen && !document.hidden) go(at % steps.length + 1) }, 6000)
}
if ($('#lanes')) {
  $('#lanes').innerHTML = [['', 'the game you were asked about'], ['Shared files', 'never carried'], ['Screen sharing', 'never carried'], ['Any other app', 'blocked until you allow it']].map((l, i) => `<div class="lane"><div class="track"><i style="animation-delay:${-i * .6}s"></i></div><div><b>${l[0]}</b><span>${l[1]}</span></div></div>`).join('')
  $('#yes').onclick = () => act.allow(true); $('#no').onclick = () => act.allow(false)
  on(() => {
    const ok = S.allowed && !S.asking, g = S.game; for (const [k, v] of [['game', g.title], ['port', g.port], ['path', S.path()]]) document.querySelectorAll(`.ask [data-${k}]`).forEach(e => e.textContent = v)
    $('#lanes b').textContent = g.title; $('#lanes .lane').classList.toggle('ok', ok); $('#yes').setAttribute('aria-pressed', ok); $('#no').setAttribute('aria-pressed', !ok)
    $('#say').textContent = ok ? `${g.title} gets through. Everything else still stops at the edge. You can switch it off again, even mid-game.` : `Everything stops at the edge, including ${g.title}. Scroll up: sam has frozen on your screen.`
  })
}
