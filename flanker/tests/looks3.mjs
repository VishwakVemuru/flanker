import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--sleep-fast', '--tabs', 'https://en.wikipedia.org/wiki/Moon,https://www.theverge.com/,https://github.com/gorhill/uBlock,https://news.ycombinator.com/,https://example.com'])
for (let i = 0; i < 5; i++) { await f.ui.run(`send('show', S.tabs[${i}].id)`); await sleep(2500) } await sleep(17000)
await f.ui.mouse('mouseMoved', 30, 250); await sleep(900); f.screen('logs/s3a.png'); const m = await f.ui.at('#mem'); await f.ui.click(m.x, m.y); await sleep(600); f.screen('logs/s3b.png')
await f.ui.mouse('mouseMoved', 900, 20); await sleep(800); await f.ui.run(`send('show', S.tabs[1].id)`); await sleep(350); f.screen('logs/s3c.png'); await sleep(4000); f.screen('logs/s3d.png')
console.log(JSON.stringify(await f.ui.run('S.tabs.map(t=>(t.title||"").slice(0,14)+":"+(t.sleep||"awake"))')), f.ui.errors); await f.close(); process.exit(0)
