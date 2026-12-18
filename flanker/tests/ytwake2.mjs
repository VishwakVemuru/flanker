import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--tabs', 'https://www.youtube.com/watch?v=kJQP7kiw5Fk,https://example.com']); await sleep(9000)
for (let i = 0; i < 3; i++) {
  const y = await f.page('youtube.com'); await y.run("document.querySelector('video')?.pause()"); y.close(); await sleep(2500)
  await f.ui.run(`send('show', S.tabs[1].id)`); await sleep(1000); await f.ui.run(`send('nap', S.tabs[0].id)`); await sleep(1500); const z = await f.ui.run('S.tabs[0].sleep')
  await f.ui.run(`send('show', S.tabs[0].id)`); let r = null; for (let k = 0; k < 40 && !r; k++) { await sleep(500); const p = await f.page('youtube.com').catch(() => null); if (p) { r = await p.run(`window.ytInitialPlayerResponse&&document.querySelector('video')?{fields:['adPlacements','adSlots','playerAds'].filter(k=>ytInitialPlayerResponse[k]!==undefined),ad:document.querySelector('#movie_player')?.classList.contains('ad-showing')}:null`); p.close() } }
  console.log(`round ${i + 1}: slept as "${z}", after waking: ${JSON.stringify(r)}`); await sleep(4000) }
f.screen('logs/ytwoke.png'); await f.close(); process.exit(0)
