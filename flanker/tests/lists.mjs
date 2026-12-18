import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://www.theverge.com/'], 9472, true, 'profile-test4'); await sleep(9000)
const before = await f.ui.run('S.blocked'); const t0 = Date.now()
await f.ui.run(`window.st=null;chrome.webview.addEventListener('message',e=>{if(e.data.settings)st=e.data.settings.lists}); chrome.webview.postMessage('settings|update')`)
let s; for (let i = 0; i < 120; i++) { await sleep(1000); s = await f.ui.run('st'); if (s && !s.updating && (s.updated || s.error)) break }
console.log('update:', JSON.stringify(s), 'took', Math.round((Date.now() - t0) / 1000), 's')
await f.ui.run(`chrome.webview.postMessage('reload|')`); await sleep(9000)
console.log('ads blocked on The Verge before:', before, 'after the swap:', await f.ui.run('S.blocked'))
console.log('files:', fs.readdirSync('profile-test4/lists').length, 'errors', JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
