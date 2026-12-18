import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--tabs', 'https://www.youtube.com/watch?v=kJQP7kiw5Fk,https://example.com']); await sleep(9000); const o = []
for (let i = 0; i < 3; i++) { await f.ui.run(`send('show', S.tabs[1].id)`); await sleep(800); await f.ui.run(`send('nap', S.tabs[0].id)`); await sleep(1500); const z = await f.ui.run('S.tabs[0].sleep')
  await f.ui.run(`send('show', S.tabs[0].id)`); let r; for (let k = 0; k < 30 && !r; k++) { await sleep(500); const y = await f.page('youtube.com').catch(() => null); if (y) { r = await y.run(`window.ytInitialPlayerResponse?['adPlacements','adSlots','playerAds'].filter(k=>ytInitialPlayerResponse[k]!==undefined):null`); y.close() } }
  o.push(`slept: ${z}, ad data after waking: ${JSON.stringify(r)}`) }
console.log(o.join('\n')); f.screen('logs/ytwoke.png'); await f.close(); process.exit(0)
