import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
const srv = http.createServer((q, s) => { s.setHeader('content-type', 'text/html'); s.end({
  '/typed': `<title>typing</title><textarea id=t style="width:400px;height:100px"></textarea>`,
  '/call': `<title>call</title><script>navigator.mediaDevices.getUserMedia({video:true,audio:true}).then(m=>{window.live=m;document.title='call live'},e=>document.title='call '+e.name)</script>`,
  '/long': `<title>long page</title>${'<p>line</p>'.repeat(800)}`,
  '/store': `<title>storage</title><script>sessionStorage.x=sessionStorage.x||Math.random();document.title='storage '+sessionStorage.x.slice(0,6)</script>` }[q.url] ?? 'x') }).listen(9557, '127.0.0.1')
const L = 'http://localhost:9557', R = {}
const f = await launch(['--sleep-fast', '--chromium', '--use-fake-device-for-media-stream', '--tabs', [`${L}/typed`, `${L}/call`, 'https://www.youtube.com/watch?v=JGwWNGJdvx8', `${L}/long`, 'https://en.wikipedia.org/wiki/Moon', `${L}/store`, 'https://example.com'].join(',')])
const S = () => f.ui.run('S.tabs.map(t=>`${(t.title||t.url).slice(0,18)}: ${t.sleep||"awake"}${t.why?" ("+t.why+")":""}`)'), go = async n => { await f.ui.run(`send('show', S.tabs[${n}].id)`); await sleep(400) }
try {
  // tabs opened together now load a few at a time: visit each once, as a person would
  await sleep(3000); for (let i = 6; i >= 0; i--) { await f.ui.run(`send('show', S.tabs[${i}].id)`); await sleep(1500) }
  console.log('step 11', new Date().toISOString().slice(11,19))
  await sleep(3000); const ty = await f.page('/typed'); await ty.click(100, 50); await ty.send('Input.insertText', { text: 'half-written reply' })
  console.log('step 12', new Date().toISOString().slice(11,19))
  await go(2); await sleep(5000); await go(3); const lo = await f.page('/long'); await lo.run('scrollTo(0,6000)'); await sleep(300)
  console.log('step 13', new Date().toISOString().slice(11,19))
  await go(5); const st = await f.page('/store'); R['storage before'] = await st.run('document.title')
  console.log('step 14', new Date().toISOString().slice(11,19))
  await go(6); R['a moment later'] = await S(); await sleep(26000); R['after the sleep timers'] = await S(); R['web views still alive'] = (await f.list()).length - 1
  console.log('step 15', new Date().toISOString().slice(11,19))
  await go(3); await sleep(4000); R['long page woke at scroll'] = await (await f.page('/long')).run('Math.round(scrollY)')
  console.log('step 16', new Date().toISOString().slice(11,19))
  await go(5); await sleep(3000); R['sessionStorage after waking'] = await (await f.page('/store')).run('document.title')
  console.log('step 17', new Date().toISOString().slice(11,19))
  await go(2); await sleep(9000); const y = await f.page('youtube.com'); R['YouTube after waking'] = await y.run(`['adPlacements','adSlots','playerAds'].filter(k=>window.ytInitialPlayerResponse?.[k]!==undefined)`)
  console.log('step 18', new Date().toISOString().slice(11,19))
  R['visible tabs'] = await f.ui.run('S.tabs.filter(t=>!t.sleep).length'); R['order and active before the kill'] = await f.ui.run('({tabs:S.tabs.map(t=>(t.title||t.url).slice(0,16)),active:here().title})'); await sleep(1500)
  console.log('step 19', new Date().toISOString().slice(11,19))
} catch (e) { R.fail = e.stack }
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1))
// a sudden kill, then start again
f.app.kill('SIGKILL'); await sleep(2500)
const g = await launch([], 9377, false); await sleep(5000); console.log('after a sudden kill:', JSON.stringify(await g.ui.run('({tabs:S.tabs.map(t=>(t.title||t.url).slice(0,16)+(t.sleep?" z":"")),active:here().title})')), 'web views loaded:', (await g.list()).length - 1); await g.close(); process.exit(0)
