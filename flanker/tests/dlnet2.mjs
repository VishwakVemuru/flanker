import path from 'node:path'; import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'; import { serve } from './dlserve.mjs'
serve(); const dir = path.resolve('logs/dl'); fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
const f = await launch(['--url', 'https://example.com/', '--download-dir', dir], 9399, true, 'profile-test3')
const y = await f.page('example.com'); for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete' && await y.run('document.readyState') === 'complete') break; await sleep(250) }
await f.ui.run(`window.all=[];chrome.webview.addEventListener('message',e=>{if(e.data.downloads)all.push(JSON.stringify(e.data.downloads))})`)
console.log('nav', JSON.stringify(await y.send('Page.navigate', { url: 'http://127.0.0.1:9560/file/x.bin?mode=plain' })))
for (let i = 0; i < 6; i++) { await sleep(1000); const a = await f.ui.run('all.splice(0)'); console.log(i, JSON.stringify(await f.ui.run('[typeof all, performance.timeOrigin, document.getElementById("dlb").hidden, document.getElementById("dll").children.length, document.getElementById("dlsum").textContent]')), a?.length, JSON.stringify(a?.at?.(-1))?.slice(0, 200), (await f.list()).map(t => t.url).join(' ')) }
console.log(fs.readdirSync(dir)); await f.close(); process.exit(0)
