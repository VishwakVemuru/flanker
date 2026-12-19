import { launch, sleep } from './cdp2.mjs'
const f = await launch([], 9490, true, 'profile-test4'); await sleep(3500)
await f.ui.run(`window.u=[];chrome.webview.addEventListener('message',e=>{if(e.data.update)u.push(e.data.update)}); chrome.webview.postMessage('page|flanker://settings')`); await sleep(1500)
await f.ui.run(`chrome.webview.postMessage('update|check')`); await sleep(5000)
console.log(JSON.stringify(await f.ui.run('u')), await f.ui.run(`[...document.querySelectorAll('#pl .opt')].slice(-2).map(n=>n.innerText.replace(/\\n/g,' | '))`)); await f.close(); process.exit(0)
