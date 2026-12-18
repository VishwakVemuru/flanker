import path from 'node:path'; import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'; import { serve } from './dlserve.mjs'
serve(); const dir = path.resolve('logs/dl'); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
const f = await launch(['--url', 'http://127.0.0.1:9560/', '--download-dir', dir, '--pin'], 9390, true, 'profile-test3')
const shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
const y = await f.page('9560'); for (let i = 0; i < 40; i++) { if (await f.ui.run('document.readyState') === 'complete' && await y.run('document.readyState') === 'complete') break; await sleep(250) }
await y.run(`location.href='/file/Holiday video.mp4?mode=throttle&rate=1048576'`); await sleep(800)
await f.ui.run(`chrome.webview.postMessage('new|')`); await sleep(1200); await f.ui.run(`chrome.webview.postMessage('go|http://127.0.0.1:9560/file/report.pdf?mode=norange&rate=262144')`); await sleep(2500)
await f.ui.run(`$('dlb').click()`); await sleep(600); await shot('logs/d1.png')
console.log('errors', JSON.stringify(f.ui.errors), 'bar height', await f.ui.run(`$('bar').offsetHeight`))
for (let i = 0; i < 30; i++) { await sleep(1000); const s = await f.ui.run(`[...document.querySelectorAll('.dl')].map(n=>n.className).join()`); if (s.includes('dl done') && !s.includes('going')) break }
await f.ui.run(`$('dlp').hidden=false`); await sleep(1500); await shot('logs/d2.png'); await f.close(); process.exit(0)
