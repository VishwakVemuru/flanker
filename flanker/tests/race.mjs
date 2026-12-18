import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://example.com']); await sleep(2500); let ok = 0, bad = 0, none = 0; const V = ['JGwWNGJdvx8', 'kJQP7kiw5Fk', 'OPf0YbXqDm0', 'hT_nvWreIhg', 'arj7oStGLkU', '0e3GPea1Tyg']
for (let i = 0; i < 30; i++) { await f.ui.run(`send('go','https://${i % 2 ? 'example.com' : 'www.wikipedia.org'}/')`); await sleep(1800); await f.ui.run(`send('go','https://www.youtube.com/watch?v=${V[i % 6]}')`)
  let r; for (let k = 0; k < 24; k++) { await sleep(400); const y = await f.page('').catch(() => null); if (!y) continue; r = await y.run(`document.readyState!=='loading'&&location.host==='www.youtube.com'&&window.ytInitialPlayerResponse?{ads:['adPlacements','adSlots','playerAds'].filter(k=>ytInitialPlayerResponse[k]!==undefined)}:null`); y.close(); if (r) break }
  !r ? none++ : r.ads.length ? bad++ : ok++ }
console.log({ clean: ok, 'ad data got through': bad, 'did not load': none }); await f.close(); process.exit(0)
