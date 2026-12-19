import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--pin'], 9488, false, 'profile-test6'); await sleep(4000)
const shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
await f.ui.run(`chrome.webview.postMessage('page|flanker://notes')`); await sleep(900)
await f.ui.run(`$('ntext').value='Trip plan\\n\\nBook trains on Friday. Pack the charger.'; $('ntext').dispatchEvent(new Event('input'))`); await sleep(500); await shot('logs/pb1.png')
await f.ui.run(`chrome.webview.postMessage('page|flanker://archive')`); await sleep(800); await shot('logs/pb2.png')
console.log(JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
