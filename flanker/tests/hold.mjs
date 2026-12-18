import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://example.com']); await sleep(3000); const t0 = Date.now(); await f.ui.run(`send('go','https://www.youtube.com/watch?v=JGwWNGJdvx8')`)
for (let i = 0; i < 9; i++) { await sleep(1500); console.log(((Date.now() - t0) / 1000).toFixed(1), JSON.stringify(await f.ui.run('({t:here().title,u:here().url,l:here().loading,b:S.blocked})')), (await f.list()).map(t => t.url.slice(0, 50)).join(' | ')) }
f.screen('logs/hold.png'); await f.close(); process.exit(0)
