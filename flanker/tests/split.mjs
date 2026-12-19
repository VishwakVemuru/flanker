import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
http.createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.end(`<title>p${q.url.slice(1)}</title><h1>${q.url}</h1>`) }).listen(9593, '127.0.0.1')
const R = {}, f = await launch(['--tabs', 'http://localhost:9593/a,http://localhost:9593/b'], 9484, true, 'profile-test4'); await sleep(4000)
const ui = c => f.ui.run(`chrome.webview.postMessage(${JSON.stringify(c)})`)
const a = await f.page('9593/a'), b0 = await f.page('9593/b')
R.widthBefore = await a.run('innerWidth')
await ui('tab|split:' + await f.ui.run('S.tabs[1].id')); await sleep(1500)
const b = await f.page('9593/b')
R.state = await f.ui.run('S.split'); R.widths = [await a.run('innerWidth'), await b.run('innerWidth')]; R.bothVisible = [await a.run('document.visibilityState'), await b.run('document.visibilityState')]
await f.ui.run(`chrome.webview.postMessage('show|' + S.split[1])`); await sleep(500); R.activeAfterPickingRight = await f.ui.run('here().title')
R.splitStill = await f.ui.run('!!S.split'); R.marker = await f.ui.run(`!$('splitx').hidden`)
await ui('unsplit|'); await sleep(800); R.afterUnsplit = { split: await f.ui.run('S.split'), width: await b.run('innerWidth'), otherVisible: await a.run('document.visibilityState') }
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
