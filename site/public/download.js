// Works out which download fits this computer, and shows what to do once it's downloading.
const $ = q => document.querySelector(q), ua = navigator.userAgent, still = matchMedia('(prefers-reduced-motion:reduce)').matches
async function detect() {
  if (/Android|iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1)) return { no: 'WAN Party runs on computers, so open this page on your Mac or Linux machine.' }
  if (/Windows/.test(ua)) return { no: "There's no Windows version yet. These are for Mac and Linux." }
  const d = await navigator.userAgentData?.getHighEntropyValues?.(['architecture', 'bitness', 'platformVersion']).catch(() => null), arm = d?.architecture === 'arm' || /aarch64|arm64/i.test(ua)
  if (/Mac/.test(ua)) {
    if (d?.architecture === 'x86') return { no: 'This looks like a Mac with an Intel chip. WAN Party needs Apple silicon (M1 or newer).' }
    if (d?.platformVersion && parseInt(d.platformVersion) < 15) return { os: 'mac', say: 'This Mac looks like it has an older macOS. WAN Party needs macOS 15 or newer.' }
    return { os: 'mac' }
  }
  if (/Linux/.test(ua) && !/CrOS/.test(ua)) return d?.architecture === 'x86' && d.bitness === '32' ? { no: 'This looks like 32-bit Linux. WAN Party needs 64-bit.' } : { os: arm ? 'linux-arm' : 'linux' }
  return {}
}
detect().then(({ os, no, say }) => {
  for (const box of document.querySelectorAll('.downloads')) {
    const mine = box.querySelector(`[data-os="${os}"]`), hint = box.querySelector('.hint')
    if (mine) { mine.classList.add('mine'); mine.insertAdjacentHTML('beforeend', '<em>Looks like yours</em>'); mine.parentNode.prepend(mine) }
    if (no ?? say) { hint.textContent = no ?? say; hint.hidden = false }
  }
})

const NAME = { mac: 'WAN Party for Mac', linux: 'WAN Party for Linux', 'linux-arm': 'WAN Party for Linux on ARM' }
function after(os) {
  $('.after')?.remove(); const was = document.activeElement, box = document.createElement('div'); box.className = 'after'
  box.innerHTML = `<svg class="arrow" viewBox="0 0 300 220" aria-hidden="true"><path class="line" pathLength="1" d="M20 190 C60 222 150 205 150 150 C150 105 92 108 96 150 C101 206 250 205 250 28"/><path class="tip" pathLength="1" d="M218 58 L250 22 L282 58"/></svg>${['#ff4d6d', '#ff8a3d', '#4ade80', '#2dd4bf', '#38bdf8', '#818cf8', '#f472b6'].map((c, i) => `<i style="background:${c};animation-delay:${.5 + i * .11}s"></i>`).join('')}
<div class="note" role="dialog" aria-labelledby="after-t" tabindex="-1"><button class="x" aria-label="Close">×</button><h2 id="after-t">It's on its way!</h2><p>${NAME[os]} should appear in your browser's downloads, up there. Then:</p><div class="steps2"></div><p class="again">Nothing happened? <a href="/download/${os}">Try again</a>, or get it <a href="https://github.com/bilbof/wanparty/releases/latest">from GitHub</a>.</p></div>`
  box.querySelector('.steps2').append($(os === 'mac' ? '#note-mac' : '#note-linux').content.cloneNode(true)); document.body.append(box); copies(box)
  const note = box.querySelector('.note'); note.focus({ preventScroll: true })
  const close = () => { removeEventListener('keydown', esc); if (still) box.remove(); else box.animate({ opacity: [1, 0] }, 180).onfinish = () => box.remove(); was?.focus?.({ preventScroll: true }) }, esc = e => { if (e.key === 'Escape') close() }
  addEventListener('keydown', esc); box.querySelector('.x').onclick = close
}
addEventListener('click', e => { const a = e.target.closest('a[href^="/download/"]'); if (a && e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey && !a.closest('.after')) { const os = a.getAttribute('href').split('/').pop(); setTimeout(after, 350, os) } })
/** A copy button on every block of commands. */
export function copies(root) { for (const p of root.querySelectorAll('pre')) { if (p.closest('.term') || p.querySelector('.copy')) continue; const text = p.textContent.trim(), b = document.createElement('button'); b.className = 'copy'; b.textContent = 'Copy'; b.onclick = async () => { try { await navigator.clipboard.writeText(text); b.textContent = 'Copied' } catch { b.textContent = 'Press ⌘C or Ctrl+C'; getSelection().selectAllChildren(p) } setTimeout(() => b.textContent = 'Copy', 1600) }; p.append(b) } }
