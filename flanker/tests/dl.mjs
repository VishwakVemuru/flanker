// Downloads through Flanker against the misbehaving server: speed, and an exact byte-for-byte result every time.
import fs from 'node:fs'; import path from 'node:path'; import { launch, sleep } from './cdp2.mjs'; import { serve, data, hash, stats, SIZE } from './dlserve.mjs'
const want = hash(data), dir = path.resolve('logs/dl'); serve()
const cases = (process.argv[2] || 'throttle:split,throttle:plain,cookie:split,norange:split,ignore:split,drop:split,busy:split').split(',')
const out = []
for (const [n, c] of cases.entries()) {
  const [mode, how] = c.split(':'); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
  const rate = mode === 'plain' ? 0 : 2 << 20 // every connection capped at 2 MB/s, as many real servers do
  const f = await launch(['--url', 'http://127.0.0.1:9560/', '--download-dir', dir, ...(how === 'plain' ? ['--plain-downloads'] : [])], 9380 + n, true, 'profile-test3')
  const y = await f.page('9560')
  for (let i = 0; i < 40; i++) { const u = await f.ui.run('location.href + document.readyState'), p = await y.run('document.readyState'); if (u === 'https://flanker.example/app.htmlcomplete' && p === 'complete') break; await sleep(250) }
  await f.ui.run(`window.dls=[];chrome.webview.addEventListener('message',e=>{if(e.data.downloads)window.dls=e.data.downloads})`)
  for (const k in stats) stats[k] = 0
  if (process.env.DEBUG) console.log('targets', (await f.list()).map(t => t.url), 'ui test', JSON.stringify(await f.ui.run('[typeof window.dls, performance.timeOrigin, location.href]')))
  const t0 = Date.now(); await y.run(`location.href='/file/${mode}-${how}.bin?mode=${mode}&rate=${mode === 'busy' || mode === 'drop' || mode === 'throttle' || mode === 'cookie' ? rate : 0}'`)
  let d, seen = 0
  if (process.env.DEBUG) { await sleep(3000); console.log('after 3s', JSON.stringify(await f.ui.run('[window.dls, performance.timeOrigin, location.href, document.readyState]')), 'page', await y.run('location.href'), 'server', JSON.stringify(stats)) }
  for (let i = 0; i < 400; i++) { await sleep(500); d = (await f.ui.run('window.dls'))?.[0]; if (d) seen = Math.max(seen, d.conns); if (d && ['done', 'failed', 'cancelled'].includes(d.state)) break }
  const secs = (Date.now() - t0) / 1000, file = path.join(dir, `${mode}-${how}.bin`)
  const ok = fs.existsSync(file) && hash(fs.readFileSync(file)) === want
  const marked = (() => { try { return fs.readFileSync(file + ':Zone.Identifier', 'utf8').includes('ZoneId=3') } catch { return false } })()
  const left = fs.readdirSync(dir).filter(n => n.endsWith('.flanker'))
  const r = { case: c, state: d?.state, error: d?.error || '', seconds: +secs.toFixed(1), MBps: +(SIZE / 1048576 / secs).toFixed(1), connections: seen, sameBytes: ok, internetMark: marked, leftovers: left.length, server: { ...stats } }
  console.log(JSON.stringify(r)); out.push(r); await f.close()
}
fs.writeFileSync('logs/dl.json', JSON.stringify(out, null, 1)); process.exit(0)
