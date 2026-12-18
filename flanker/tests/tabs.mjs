import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
const srv = http.createServer((q, s) => { const u = q.url; if (u === '/hop') { s.writeHead(302, { location: 'https://www.youtube.com/watch?v=JGwWNGJdvx8' }); return s.end() }
  s.setHeader('content-type', 'text/html'); s.end(u === '/child' ? `<title>child</title><script>opener&&opener.postMessage('hello from child','*')</script>` : `<title>opener</title><body style="margin:0"><button id=b style="width:300px;height:100px" onclick="window.open('/child')">open</button><a id=a href="/two" target=_blank style="display:block;width:300px;height:100px">link</a><script>onmessage=e=>window.got=e.data;window.auto=window.open('/child')</script>`) }).listen(9555, '127.0.0.1')
const R = {}, probe = `(()=>{const p=document.querySelector('#movie_player');let r=null;try{r=p.getPlayerResponse()}catch{}const k=['adPlacements','adSlots','playerAds'];return{live:!!r,fields:k.filter(x=>r&&r[x]!==undefined),first:k.filter(x=>window.ytInitialPlayerResponse?.[x]!==undefined),ad:!!p?.classList.contains('ad-showing')}})()`
const f = await launch(['--url', 'http://localhost:9555/']), T = () => f.ui.run('S.tabs.map(t=>t.title||t.url)')
try {
  const p = await f.page('9555'); await sleep(1500); R['pop-up nobody asked for is blocked'] = (await T()).length === 1 && (await p.run('String(window.auto)')) === 'null'
  await p.click(100, 50); await sleep(2500); R['window.open makes a tab'] = await T(); R['child can talk to its opener'] = await p.run('window.got')
  R['new tab is shown'] = await f.ui.run('here().title')
  await f.ui.run(`rows.get(1).click()`); await sleep(400); await p.click(100, 150); await sleep(2000); R['link makes a tab'] = (await T()).length
  await f.ui.run(`fresh.click()`); await sleep(600); R['empty tab'] = await f.ui.run(`({start:!$('start').hidden,active:here().url,pages:S.tabs.length})`); R['web views alive (empty tab needs none)'] = (await f.list()).length - 1
  f.screen('logs/start.png')
  await f.ui.run(`shut(S.active)`); await sleep(700); R['closing goes to a neighbour'] = await f.ui.run('({n:S.tabs.length,now:here().title||here().url})')
  // YouTube's own rules must be in place on the first load, however the page is reached
  for (const [n, go] of [['typed after another site', async () => { await f.ui.run(`send('go','https://www.youtube.com/watch?v=JGwWNGJdvx8')`) }], ['redirect', async () => { await f.ui.run(`send('go','https://example.com')`); await sleep(2500); await f.ui.run(`send('go','http://localhost:9555/hop')`) }], ['reload', async () => { await f.ui.run(`send('reload')`) }], ['back, then forward', async () => { await f.ui.run(`send('back')`); await sleep(2500); await f.ui.run(`send('fwd')`) }], ['shield off', async () => { await f.ui.run(`send('shield')`) }], ['shield on again', async () => { await f.ui.run(`send('shield')`) }]]) {
    await go(); await sleep(9000); const y = await f.page('youtube.com/watch'); R['YouTube, ' + n] = JSON.stringify(await y.run(probe)) + ' ' + JSON.stringify(await f.ui.run('({blocked:S.blocked,off:S.off})')); y.close() }
} catch (e) { R.fail = e.stack }
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
