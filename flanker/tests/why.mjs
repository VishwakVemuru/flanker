import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--tabs', 'https://www.youtube.com/watch?v=kJQP7kiw5Fk,https://example.com']); await sleep(9000)
const y = await f.page('youtube.com'); await y.run("document.querySelector('video')?.pause()"); await sleep(2500)
console.log('state', JSON.stringify(await f.ui.run('S.tabs.map(t=>({t:t.title.slice(0,12),why:t.why,audio:t.audio,loading:t.loading,sleep:t.sleep}))')), 'paused', await y.run("document.querySelector('video')?.paused"))
await f.ui.run(`send('show', S.tabs[1].id)`); await sleep(1000); await f.ui.run(`send('nap', S.tabs[0].id)`); await sleep(1500); console.log('after nap', JSON.stringify(await f.ui.run('S.tabs.map(t=>({t:t.title.slice(0,12),why:t.why,sleep:t.sleep}))')), 'active', await f.ui.run('S.active'))
await f.close(); process.exit(0)
