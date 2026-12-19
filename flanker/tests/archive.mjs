import fs from 'node:fs'; import http from 'node:http'; import { launch, sleep, sweep } from './cdp2.mjs'
http.createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.end(`<title>p${q.url.slice(1)}</title><h1>${q.url}</h1>`) }).listen(9594, '127.0.0.1')
const P = 'profile-test5'; sweep(P); fs.rmSync(P, { recursive: true, force: true }); fs.mkdirSync(P, { recursive: true })
const day = 86400, now = Math.floor(Date.now() / 1000)
fs.writeFileSync(`${P}/session.json`, JSON.stringify({ v: 1, tabs: [{ url: 'http://localhost:9594/today', title: 'p today', active: true, used: now }, { url: 'http://localhost:9594/old', title: 'p old', used: now - 5 * day }, { url: 'http://localhost:9594/recent', title: 'p recent', used: now - day }] }))
const R = {}, f = await launch(['--sleep-fast'], 9485, false, P); await sleep(7000)
R.tabsLeft = await f.ui.run('S.tabs.map(t=>t.title)')
R.archived = JSON.parse(fs.readFileSync(`${P}/archive.json`, 'utf8')).map(x => x.title)
await f.ui.run(`chrome.webview.postMessage('page|flanker://archive')`); await sleep(800)
R.page = await f.ui.run(`[...document.querySelectorAll('#al .item .t')].map(n=>n.firstChild.textContent)`)
await f.ui.run(`document.querySelector('#al .item').click()`); await sleep(1500)
R.afterReopen = { tabs: await f.ui.run('S.tabs.map(t=>t.title||t.url)'), archive: JSON.parse(fs.readFileSync(`${P}/archive.json`, 'utf8')).length }
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
