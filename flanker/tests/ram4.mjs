import { launch, sleep } from './cdp2.mjs'
const out = {}
for (const [name, fresh, profile, port] of [['no extensions', true, 'profile-test4', 9440], ['with Dark Reader', false, 'profile-test3', 9441]]) {
  const f = await launch(['--url', 'https://en.wikipedia.org/wiki/Su-27'], port, fresh, profile)
  await f.ui.run(`window.mems=[];chrome.webview.addEventListener('message',e=>{if(e.data.mem)mems.push(e.data.mem.used)})`)
  await sleep(25000); out[name] = await f.ui.run('mems.slice(-3)'); await f.close()
}
console.log(JSON.stringify(out)); process.exit(0)
