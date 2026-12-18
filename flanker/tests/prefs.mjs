import fs from 'node:fs'; import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
http.createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.setHeader('set-cookie', 'seen=1; Max-Age=99999'); r.end('<title>local</title><h1>local</h1>') }).listen(9580, '127.0.0.1')
const R = {}, f = await launch(['--url', 'http://localhost:9580/'], 9470, true, 'profile-test3')
const shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
const ui = c => f.ui.run(`chrome.webview.postMessage(${JSON.stringify(c)})`)
for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete') break; await sleep(250) }
await sleep(1500); let y = await f.page('9580')
// a site answer for the permissions list
y.run(`new Promise(r=>navigator.geolocation.getCurrentPosition(()=>r(1),()=>r(0)))`); await sleep(1000); await f.ui.run(`$('askyes').click()`); await sleep(800)
await ui('page|flanker://settings'); await sleep(1200)
R.sections = await f.ui.run(`[...document.querySelectorAll('#pl .sec')].map(n=>n.textContent)`)
R.permissions = await f.ui.run(`[...document.querySelectorAll('#pl .pitem')].map(n=>n.textContent)`)
await shot('logs/s1.png')
await ui('settings|set:' + JSON.stringify({ theme: 'dark' })); await ui('show|' + await f.ui.run('S.tabs[0].id')); await sleep(800); y = await f.page('9580')
R.pageDarkAfterDark = await y.run(`matchMedia('(prefers-color-scheme: dark)').matches`)
await ui('settings|set:' + JSON.stringify({ theme: 'light' })); await sleep(500); R.pageDarkAfterLight = await y.run(`matchMedia('(prefers-color-scheme: dark)').matches`)
await ui('settings|set:' + JSON.stringify({ search: 'duckduckgo' })); await ui('go|flanker test'); await sleep(1500); R.searchWentTo = (await f.ui.run('here().url')).slice(0, 45)
await ui('settings|set:' + JSON.stringify({ blocking: false })); await sleep(400); R.shieldWhenOff = await f.ui.run(`$('shield').textContent`)
await ui('settings|set:' + JSON.stringify({ blocking: true, theme: 'system', search: 'google' }))
await ui('go|localhost:9580/'); await sleep(1200); y = await f.page('9580'); R.cookieBefore = await y.run('document.cookie')
await ui('settings|clear:' + JSON.stringify({ what: ['cookies'], span: 0 })); await sleep(2000); await y.send('Page.reload'); await sleep(1000); y = await f.page('9580')
R.cookieAfterClear = await f.ui.run('typeof cleared') === 'boolean' ? await f.ui.run('cleared') : 'n/a'
await ui('settings|resetperm:3|http://localhost:9580'); await ui('settings|perms'); await sleep(800); R.permsAfterReset = await f.ui.run('perms.length')
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
