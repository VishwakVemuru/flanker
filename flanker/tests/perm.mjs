import fs from 'node:fs'; import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
http.createServer((q, r) => {
  if (q.url.startsWith('/f')) { r.setHeader('content-disposition', 'attachment; filename=x' + q.url.slice(2) + '.txt'); return r.end('x') }
  r.setHeader('content-type', 'text/html'); r.end(q.url === '/login' ? `<title>Sign in</title><form action="/welcome" method="post"><input name="user" autocomplete="username" value="tester"><input name="pass" type="password" autocomplete="current-password" value="s3cret-test-only"><button>Sign in</button></form>` : `<title>Asks</title><h1>asks</h1>`)
}).listen(9575, '127.0.0.1')
const R = {}, shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
const f = await launch(['--url', 'http://localhost:9575/', '--chromium', '--use-fake-device-for-media-stream'], 9420, true, 'profile-test3')
for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete') break; await sleep(250) }
let y = await f.page('9575'); await sleep(800)
const ask = () => f.ui.run(`$('ask').hidden ? null : $('askt').textContent`)
const state = n => y.run(`navigator.permissions.query({name:'${n}'}).then(p=>p.state)`)
y.run(`new Promise(r=>navigator.geolocation.getCurrentPosition(()=>r('position'),e=>r('error '+e.code)))`).then(v => R.geoResult = v)
await sleep(1200); R.geoPrompt = await ask(); await shot('logs/p1.png'); f.screen('logs/p1s.png')
await f.ui.run(`$('askyes').click()`); await sleep(1500); R.geoAfterAllow = await state('geolocation'); R.promptClosed = await f.ui.run(`$('ask').hidden`)
await y.send('Page.reload'); await sleep(1500); y = await f.page('9575'); R.geoAfterReload = await state('geolocation')
y.run(`new Promise(r=>navigator.geolocation.getCurrentPosition(()=>r('position'),e=>r('error '+e.code)))`); await sleep(1000); R.promptAgain = await ask()
y.run(`navigator.mediaDevices.getUserMedia({video:true,audio:true}).then(()=>'granted',e=>e.name)`).then(v => R.mediaResult = v)
await sleep(1500); R.mediaPrompt = await ask(); await f.ui.run(`$('askno').click()`); await sleep(1500); R.camState = await state('camera')
await y.run(`location.href='/f1'`); await sleep(700); await y.run(`location.href='/f2'`); await sleep(1500); R.downloadsPrompt = await ask(); await f.ui.run(`$('askx').click()`)
await f.ui.run(`chrome.webview.postMessage('go|localhost:9575/login')`); await sleep(1500); y = await f.page('9575/login'); await y.run(`document.querySelector('button').click()`); await sleep(2500); f.screen('logs/p2s.png')
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
