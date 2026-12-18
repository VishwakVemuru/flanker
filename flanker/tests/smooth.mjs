import fs from 'node:fs'; import { execFile } from 'node:child_process'; import { launch, sleep } from './cdp.mjs'
const f = await launch(['--url', 'https://example.com', '--glass', 'lens'])
const gpu = secs => new Promise(r => execFile('powershell', ['-NoProfile', '-Command', `$ids=@(${f.app.pid}); do { $n=$ids.Count; $ids+=@(Get-CimInstance Win32_Process | ? { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | % ProcessId) } while ($ids.Count -gt $n); $s=(Get-Counter '\\GPU Engine(*engtype_3D)\\Utilization Percentage' -SampleInterval 1 -MaxSamples ${secs} -ErrorAction SilentlyContinue).CounterSamples | ? { $p=[int]($_.InstanceName -replace '^pid_(\\d+)_.*','$1'); $ids -contains $p }; [math]::Round(($s | Measure-Object CookedValue -Sum).Sum/${secs},1)`], (e, o) => r(+o || 0)))
const raf = `new Promise(d=>{const a=[];let l=performance.now();const s=l;const g=n=>{a.push(n-l);l=n;n-s<6000?requestAnimationFrame(g):d({fps:Math.round(a.length/((l-s)/1000)),slow:a.filter(x=>x>25).length,worst:Math.round(Math.max(...a))})};requestAnimationFrame(g)})`
const out = []
for (const [n, u] of [['wiki', 'https://en.wikipedia.org/wiki/Mountain'], ['news', 'https://www.theverge.com/'], ['youtube', 'https://www.youtube.com/watch?v=JGwWNGJdvx8']]) {
  await f.go(u, 9000); await f.send('Input.synthesizeScrollGesture', { x: 500, y: 300, yDistance: -3000, speed: 3000 }); await f.run('scrollTo(0,0)'); await sleep(800) // warm up
  for (const m of ['none', 'blur', 'lens', 'lens', 'blur', 'none']) { await f.dock(`flankerTest.setMode('${m}')`); await f.run('scrollTo(0,0)'); await sleep(500)
    const g = gpu(5), r = f.run(raf); await sleep(150)
    for (let i = 0; i < 3; i++) { await f.send('Input.synthesizeScrollGesture', { x: 500, y: 300, yDistance: -1600, speed: 1600 }); await f.send('Input.synthesizeScrollGesture', { x: 500, y: 300, yDistance: 1600, speed: 1600 }) }
    out.push({ n, m, ...(await r), gpu: await g }) } }
for (const n of ['wiki', 'news', 'youtube']) for (const m of ['none', 'blur', 'lens']) { const q = out.filter(x => x.n === n && x.m === m), a = k => (q.reduce((s, x) => s + x[k], 0) / q.length).toFixed(1); console.log(n.padEnd(8), m.padEnd(5), `fps ${a('fps')}  frames over 25ms ${a('slow')}  worst ${a('worst')}ms  gpu ${a('gpu')}%`) }
console.log('errors', f.errors.length); await f.close(); process.exit(0)
