import fs from 'node:fs'; import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
const titles = { alpha: 'Alpha daily news', beta: 'Beta recipes for dinner', gamma: 'Gamma cycling routes' }
http.createServer((q, r) => { const k = q.url.slice(1) || 'alpha'; r.setHeader('content-type', 'text/html'); r.end(`<title>${titles[k] || k}</title><body style="margin:0;background:repeating-linear-gradient(45deg,#cde,#cde 20px,#9bd 20px,#9bd 40px);height:2000px"><h1>${titles[k] || k}</h1>`) }).listen(9570, '127.0.0.1')
const R = {}, shot = async n => fs.writeFileSync(n, Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
const f = await launch(['--url', 'http://localhost:9570/alpha'], 9410, true, 'profile-test3')
const ui = c => f.ui.run(`chrome.webview.postMessage(${JSON.stringify(c)})`)
for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete') break; await sleep(250) }
await sleep(1500); await ui('go|localhost:9570/beta'); await sleep(1500); await ui('star|'); await sleep(400)
R.starOnBeta = await f.ui.run(`$('star').getAttribute('aria-pressed')`)
await ui('go|localhost:9570/gamma'); await sleep(1500); R.starOnGamma = await f.ui.run(`$('star').getAttribute('aria-pressed')`)
await ui('page|flanker://history'); await sleep(800)
R.historyShown = await f.ui.run(`!$('hist').hidden`); R.historyRows = await f.ui.run(`[...document.querySelectorAll('#hl .item .t')].map(n=>n.firstChild.textContent)`); R.days = await f.ui.run(`[...document.querySelectorAll('#hl .day')].map(n=>n.textContent)`)
await shot('logs/h1.png')
await f.ui.run(`$('hq').value='recipe';$('hq').dispatchEvent(new Event('input'))`); await sleep(600); R.search = await f.ui.run(`[...document.querySelectorAll('#hl .item .t')].map(n=>n.firstChild.textContent)`)
await ui('page|flanker://bookmarks'); await sleep(800); R.bookmarks = await f.ui.run(`[...document.querySelectorAll('#ml .item .t')].map(n=>n.firstChild.textContent)`); R.tabs = await f.ui.run('S.tabs.map(t=>t.title)')
await ui('show|' + await f.ui.run('S.tabs[0].id')); await sleep(800)
await f.ui.run(`url.focus(); url.value='be'; url.dispatchEvent(new Event('input'))`); await sleep(700)
R.suggest = await f.ui.run(`[...document.querySelectorAll('#sug .sg .t')].map(n=>n.firstChild.textContent)`); f.screen('logs/h2.png')
await f.ui.run(`url.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowDown'}));url.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowDown'}))`); R.selected = await f.ui.run('url.value')
await f.ui.run(`url.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}))`); await sleep(1200); R.wentTo = await f.ui.run('here().url'); R.sugClosed = await f.ui.run(`$('sug').hidden`)
await ui('clearhist|0'); await ui('page|flanker://history'); await sleep(800); R.afterClear = await f.ui.run(`$('hl').textContent`)
R.files = fs.readdirSync('profile-test3').filter(n => /history|bookmarks/.test(n)); R.errors = f.ui.errors
console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
