import { launch, sleep } from './cdp2.mjs'
const f = await launch([], 9461, true, 'profile-test4'); await sleep(3000)
await f.ui.run(`window.got=[];chrome.webview.addEventListener('message',e=>{if(e.data.photo)got.push(e.data.photo)}); chrome.webview.postMessage('home|photo')`)
for (let i = 0; i < 40; i++) { await sleep(1000); const g = await f.ui.run('got'); if (g?.length) { console.log(JSON.stringify(g)); break } }
await f.close(); process.exit(0)
