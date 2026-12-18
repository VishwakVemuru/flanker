import path from 'node:path'; import fs from 'node:fs'; import crypto from 'node:crypto'; import { launch, sleep } from './cdp2.mjs'
const URL_ = process.argv[2], out = []
for (const [n, how] of ['split', 'plain'].entries()) {
  const dir = path.resolve('logs/dl'); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
  const f = await launch(['--url', 'https://example.com/', '--download-dir', dir, ...(how === 'plain' ? ['--plain-downloads'] : [])], 9395 + n, true, 'profile-test3')
  const y = await f.page('example.com'); for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete' && await y.run('document.readyState') === 'complete') break; await sleep(250) }
  await f.ui.run(`window.dls=[];chrome.webview.addEventListener('message',e=>{if(e.data.downloads)window.dls=e.data.downloads})`)
  const t0 = Date.now(); await y.send("Page.navigate", { url: URL_ }); let d, seen = 0
  for (let i = 0; i < 600; i++) { await sleep(250); d = (await f.ui.run('window.dls'))?.[0]; if (d) seen = Math.max(seen, d.conns); if (d && ['done', 'failed', 'cancelled'].includes(d.state)) break }
  const secs = (Date.now() - t0) / 1000, file = fs.readdirSync(dir).find(x => !x.endsWith('.flanker'))
  const r = { how, state: d?.state, seconds: +secs.toFixed(1), MBps: d ? +(d.total / 1048576 / secs).toFixed(2) : 0, connections: seen, sha: file ? crypto.createHash('sha256').update(fs.readFileSync(path.join(dir, file))).digest('hex').slice(0, 16) : null, error: d?.error }
  console.log(JSON.stringify(r)); await f.close()
}
process.exit(0)
