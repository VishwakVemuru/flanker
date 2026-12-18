import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://example.com/'], 9411, true, 'profile-test3'); await sleep(3000)
const shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
await shot('logs/r1.png'); await f.ui.run(`chrome.webview.postMessage('pin|1')`); await sleep(800); await shot('logs/r2.png'); await f.close(); process.exit(0)
