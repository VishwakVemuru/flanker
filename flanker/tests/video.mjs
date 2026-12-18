import { launch, sleep } from './cdp.mjs'
const probe = `(()=>{const v=document.querySelector('video'),p=document.querySelector('#movie_player');let r=null;try{r=p.getPlayerResponse()}catch{}return v?{t:+v.currentTime.toFixed(1),ready:v.readyState,net:v.networkState,paused:v.paused,ad:!!p?.classList.contains('ad-showing'),adFields:['adPlacements','adSlots','playerAds'].filter(k=>r&&r[k]!==undefined),status:r?.playabilityStatus?.status,warn:!!document.querySelector('ytd-enforcement-message-view-model')}:null})()`
for (const extra of [[], ['--no-dock']]) { const f = await launch(['--url', 'https://www.youtube.com/watch?v=JGwWNGJdvx8', '--glass', 'lens', ...extra]), o = []
  for (const t of [4, 5, 6, 8]) { await sleep(t * 1000); const p = await f.run(probe); o.push(p?.t) ; var last = p } console.log(extra[0] ?? 'glass on', 'time at 4/9/15/23s:', o.join(' '), JSON.stringify(last)); await f.close() }
process.exit(0)
