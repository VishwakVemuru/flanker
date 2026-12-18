import fs from 'node:fs'; import { launch, sleep } from './cdp.mjs'
const S = { wiki: ['https://en.wikipedia.org/wiki/Mountain', 560], github: ['https://github.com/gorhill/uBlock', 420], news: ['https://www.theverge.com/', 500], youtube: ['https://www.youtube.com/watch?v=arj7oStGLkU', -1], drm: ['https://bitmovin.com/demos/drm', -2], pdf: ['https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf', 0] }
const only = process.argv.slice(2), f = await launch(['--url', 'https://example.com', '--glass', 'lens']), out = {}
for (const [n, [u, y]] of Object.entries(S)) { if (only.length && !only.includes(n)) continue
  await f.go(u, 8000); if (y > 0) { await f.run(`scrollTo(0, ${y})`); await sleep(900) }
  if (y < 0) { await f.run(`(()=>{const v=[...document.querySelectorAll('video')].sort((a,b)=>b.offsetWidth-a.offsetWidth)[0];if(!v)return;v.muted=true;v.play().catch(()=>{});const r=v.getBoundingClientRect();scrollBy(0,r.bottom-innerHeight+10)})()`); await sleep(4500) }
  const s = await f.dock('flankerTest.state'), r = { dock: s?.error ?? (s ? `${s.mode} lensOk=${s.lensOk} ink=${s.ink} open=${s.open}` : s) }
  if (y < 0) r.video = await f.run(`(()=>{const v=[...document.querySelectorAll('video')].sort((a,b)=>b.offsetWidth-a.offsetWidth)[0];return v?{t:+v.currentTime.toFixed(1),paused:v.paused,drm:!!v.mediaKeys,w:v.offsetWidth}:null})()`)
  if (y < 0) await f.run(`document.querySelectorAll('video').forEach(v=>v.pause())`)
  if (s?.w) for (const m of ['none', 'blur', 'lens']) { await f.dock(`flankerTest.setMode('${m}')`); await sleep(450); await f.shot(`logs/${n}-${m}.png`) }
  if (s?.w) { const k = await f.run('devicePixelRatio'); r.box = [s.x * k, s.y * k, s.w * k, s.h * k].map(Math.round) } out[n] = r }
fs.writeFileSync('logs/boxes.json', JSON.stringify(Object.fromEntries(Object.entries(out).map(([k, v]) => [k, v.box]))));
await f.go('https://example.com', 1500); out.modal = await f.run(`(()=>{const d=document.createElement('dialog');d.textContent='hi';document.body.append(d);d.showModal();const h=document.querySelector('[aria-label="Flanker page tools"]').getBoundingClientRect();return document.elementFromPoint(h.x+30,h.y+30)?.getAttribute('aria-label')??document.elementFromPoint(h.x+30,h.y+30)?.tagName})()`)
out.errors = f.errors; console.log(JSON.stringify(out, null, 1)); await f.close(); process.exit(0)
