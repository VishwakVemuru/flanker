import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://example.com']); await sleep(2500); const o = { clean: 0, leaked: 0, 'did not load': 0 }, V = ['JGwWNGJdvx8', 'kJQP7kiw5Fk', 'OPf0YbXqDm0', 'hT_nvWreIhg', 'arj7oStGLkU', '0e3GPea1Tyg']
for (let i = 0; i < 24; i++) { await f.ui.run(`send('new')`); await sleep(350); if (i % 2) { await f.ui.run(`send('go','https://example.com')`); await sleep(1300) } await f.ui.run(`send('go','https://www.youtube.com/watch?v=${V[i % 6]}')`)
  let r; for (let k = 0; k < 25; k++) { await sleep(400); const y = await f.page('youtube.com').catch(() => null); if (!y) continue; r = await y.run(`document.readyState!=='loading'&&window.ytInitialPlayerResponse?['adPlacements','adSlots','playerAds'].filter(k=>ytInitialPlayerResponse[k]!==undefined).length+1:0`); y.close(); if (r > 0) break }
  !r ? o['did not load']++ : r > 1 ? o.leaked++ : o.clean++; await f.ui.run(`send('close',S.active)`); await sleep(500) }
console.log('brand-new tab every time:', o); await f.close(); process.exit(0)
