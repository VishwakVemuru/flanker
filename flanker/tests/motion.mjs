import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const R = {}, f = await launch(['--url', 'https://example.com/'], 9489, true, 'profile-test4'); await sleep(4000)
const y = await f.page('example.com')
await y.dock(`flankerNative('shot|')`); await sleep(1500)
R.shotCard = await f.ui.run(`!$('note').hidden && $('note').classList.contains('shot') && !!$('note').querySelector('img')?.src.startsWith('data:image/png')`)
fs.writeFileSync('logs/mo1.png', Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
await f.ui.run(`$('star').click()`); await sleep(500); R.liquidMidway = await f.ui.run(`starIcon.liquid.getAttribute('d').length > 40`); await sleep(1500); R.liquidFull = await f.ui.run(`starIcon.liquid.getAttribute('d')`); R.starred = await f.ui.run('S.starred')
await f.ui.run(`chrome.webview.postMessage('page|flanker://settings')`); await sleep(1200)
const hold = await f.ui.run(`(()=>{ const b=[...document.querySelectorAll('.btn2')].find(b=>/Hold to clear/.test(b.textContent)); return !!b })()`)
await f.ui.run(`(()=>{ const b=[...document.querySelectorAll('.btn2')].find(b=>/Hold to clear/.test(b.textContent)); b.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true})); setTimeout(()=>b.dispatchEvent(new PointerEvent('pointerup',{bubbles:true})),300) })()`); await sleep(800)
R.shortPressDidNothing = await f.ui.run(`!cleared && [...document.querySelectorAll('.btn2')].some(b=>/Hold to clear/.test(b.textContent))`)
await f.ui.run(`(()=>{ const b=[...document.querySelectorAll('.btn2')].find(b=>/Hold to clear/.test(b.textContent)); b.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true})) })()`); await sleep(1600)
R.holdCleared = await f.ui.run('cleared'); R.holdButtonFound = hold
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
