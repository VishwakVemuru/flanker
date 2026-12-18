import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const urls = fs.readFileSync('tests/twenty.ps1', 'utf8').match(/\$urls = @\(([^)]*)\)/)[1].match(/'([^']+)'/g).map(s => s.slice(1, -1))
const f = await launch(['--tabs', urls.join(',')]); await sleep(45000); const before = await f.ui.run('S.tabs.map(t=>t.sleep||"awake")')
const R = { 'asleep after loading': before.filter(s => s !== 'awake').length + ' of 20', bad: [] }
for (let i = 0; i < 20; i++) { const was = before[i]; await f.ui.run(`send('show', S.tabs[${i}].id)`); let t; for (let k = 0; k < 30; k++) { await sleep(500); t = await f.ui.run(`({title:here().title,loading:here().loading,sleep:here().sleep})`); if (!t.loading && t.title) break }
  if (!t.title || t.loading) R.bad.push(`${urls[i]} (${was}) -> ${JSON.stringify(t)}`)
  if (i === 0) { await sleep(5000); const y = await f.page('youtube.com'); R['YouTube woke ' + was] = await y.run(`['adPlacements','adSlots','playerAds'].filter(k=>window.ytInitialPlayerResponse?.[k]!==undefined)`); y.close() }
  if (i === 4) f.screen('logs/wakeshot.png') }
R['woke properly'] = 20 - R.bad.length + ' of 20'; R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
