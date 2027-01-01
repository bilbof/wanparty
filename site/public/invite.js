// The invite page. The code stays in the part of the link after the #, which is never sent to the website.
const $ = id => document.getElementById(id)
function show() {
  // Only an exact code gets through, so nothing else in a link can end up in the page or in what's opened.
  const m = location.hash.match(/^#(wanparty1[a-z2-7]{77})$/i), code = m && m[1].toLowerCase()
  $('good').hidden = !code; $('bad').hidden = !!code; $('said').textContent = ''
  if (code) { $('open').href = 'wanparty://join/' + code; $('copy').dataset.code = code }
}
$('open').onclick = () => { $('said').textContent = 'Nothing happened? Install WAN Party first, or copy the invite and then open WAN Party.' }
$('copy').onclick = async () => {
  const link = 'wanparty://join/' + $('copy').dataset.code
  try { await navigator.clipboard.writeText(link); $('said').textContent = 'Copied. Now open WAN Party.' } catch { $('said').textContent = 'Copy this: ' + link }
}
addEventListener('hashchange', show); show()
