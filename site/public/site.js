import { copies } from './download.js'
copies(document)
for (const a of document.querySelectorAll('.nav a:not(.logo)')) if (a.pathname === location.pathname && a.host === location.host) a.setAttribute('aria-current', 'page')
if (document.querySelector('#scene')) import('./home.js')
if (document.querySelector('#good')) import('./invite.js')
