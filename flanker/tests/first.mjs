import { launch, sleep } from './cdp.mjs'
const f = await launch(['--url', process.argv[2], '--glass', 'lens']); await sleep(9000)
const s = await f.dock('flankerTest.state'); console.log('dock', JSON.stringify(s))
console.log('page can see:', JSON.stringify(await f.run(`({native: typeof flankerNative, test: typeof flankerTest, host: !!document.querySelector('[aria-label="Flanker page tools"]'), shadow: document.querySelector('[aria-label="Flanker page tools"]')?.shadowRoot ?? null})`)))
console.log('full', await f.shot('logs/first.png')); if (s?.w) for (const m of ['none', 'blur', 'lens']) { await f.dock(`flankerTest.setMode('${m}')`); await sleep(500); console.log(m, await f.shot(`logs/first-${m}.png`, { x: s.x - 40, y: s.y - 30, width: s.w + 80, height: s.h + 55, scale: 2 })) }
console.log('errors', f.errors); await f.close(); process.exit(0)
