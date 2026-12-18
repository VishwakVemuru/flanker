import path from 'node:path'; import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'; import { serve } from './dlserve.mjs'
serve(); const dir = path.resolve('logs/dl'); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
const f = await launch(['--url', 'http://127.0.0.1:9560/', '--download-dir', dir, '--plain-downloads'], 9377, true, 'profile-test3')
const y = await f.page('9560'); await f.ui.run(`window.all=[];chrome.webview.addEventListener('message',e=>{if(e.data.downloads)all.push(JSON.stringify(e.data.downloads))})`)
await y.run(`location.href='/file/p.bin?mode=throttle&rate=2097152'`)
for (let i = 0; i < 40; i++) { await sleep(1000); const a = await f.ui.run('all.splice(0)'); console.log(i, a.length, a.at(-1)?.slice(0, 200)) }
console.log(fs.readdirSync(dir)); await f.close(); process.exit(0)
