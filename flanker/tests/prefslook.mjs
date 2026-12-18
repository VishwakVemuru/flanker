import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch([], 9471, false, 'profile-test3'); await sleep(3500)
for (const [p, n] of [['flanker://settings', 'logs/s2.png'], ['flanker://history', 'logs/s3.png']]) { await f.ui.run(`chrome.webview.postMessage('page|${p}')`); await sleep(1200); fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')) }
await f.ui.run(`document.querySelector('#prefs').scrollTop = 900`); await f.ui.run(`chrome.webview.postMessage('page|flanker://settings')`); await sleep(800); await f.ui.run(`document.querySelector('#prefs').scrollTop = 1200`); await sleep(400)
fs.writeFileSync('logs/s4.png', Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); console.log(JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
