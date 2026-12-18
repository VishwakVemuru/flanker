import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', process.argv[2] ?? 'https://en.wikipedia.org/wiki/Mountain']), p = await f.page('http'); await sleep(6000)
f.screen('logs/side0.png'); console.log('tabs', JSON.stringify(await f.ui.run('S.tabs')), 'ui errors', f.ui.errors)
await f.ui.mouse('mouseMoved', 30, 200); await sleep(900); f.screen('logs/side1.png')
const before = await f.ui.run('timings'); await f.ui.mouse('mouseMoved', 700, 20); await sleep(900); f.screen('logs/side2.png')
for (let i = 0; i < 5; i++) { await f.ui.mouse('mouseMoved', 30, 200); await sleep(700); await f.ui.mouse('mouseMoved', 700, 20); await sleep(700) }
console.log('hover to open (ms)', JSON.stringify(await f.ui.run('timings')), 'lens', await f.ui.run(`getComputedStyle(side).backdropFilter`), 'plain', await f.ui.run(`root.className`)); console.log('errors', f.ui.errors, p.errors); await f.close(); process.exit(0)
