import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const list = [['dark-reader', 'eimadpbcbfnmbkopoojfekhnkhdbieeh'], ['google-translate', 'aapbdbdomjkkjkaonfhkkikfgjllcleb'], ['bitwarden-password-manager', 'nngceckbapebfimnlniiiahkandclblb']]
const R = {}, f = await launch(['--url', `https://chromewebstore.google.com/detail/${list[0][0]}/${list[0][1]}`], 9430, true, 'profile-test3')
const shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete') break; await sleep(250) }
await f.ui.run(`window.notes=[];chrome.webview.addEventListener('message',e=>{if(e.data.extnote)notes.push(e.data.extnote)})`)
for (const [slug, id] of list) {
  await f.ui.run(`chrome.webview.postMessage('go|https://chromewebstore.google.com/detail/${slug}/${id}')`); await sleep(4000)
  const button = await f.ui.run(`$('addext').hidden ? 'hidden' : $('addext').textContent`); if (slug === 'dark-reader') await shot('logs/e1.png')
  await f.ui.run(`$('addext').click()`); let n
  for (let i = 0; i < 60; i++) { await sleep(500); n = (await f.ui.run('notes')).filter(x => x.id === id && x.state !== 'getting').at(-1); if (n) break }
  R[slug] = { button, result: n?.state, why: n?.why || '', name: n?.name }
}
await sleep(1000); R.installed = await f.ui.run('exts.map(x=>x.name+(x.on?"":" (off)")+(x.popup?" +popup":""))'); R.toolbarIcons = await f.ui.run(`$('exts').children.length`)
await f.ui.run(`chrome.webview.postMessage('go|https://example.com/')`); await sleep(3500)
const y = await f.page('example.com'); R.darkReaderEffect = await y.run(`getComputedStyle(document.documentElement).backgroundColor + ' / ' + getComputedStyle(document.body).backgroundColor + ' / style tags: ' + document.querySelectorAll('style.darkreader').length`)
await shot('logs/e2.png')
console.log(JSON.stringify(R, null, 1)); const all = await f.ui.run('exts'); console.log('exts raw', JSON.stringify(all).slice(0, 300)); const dr = (Array.isArray(all) ? all : []).find(x => /dark/i.test(x.name)); await f.ui.run(`chrome.webview.postMessage('ext|popup:${dr?.id}')`); await sleep(3000)
R.popupTab = (await f.list()).filter(t => t.url.startsWith('chrome-extension')).map(t => t.title + ' ' + t.url.slice(0, 80)); f.screen('logs/e3.png')
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
