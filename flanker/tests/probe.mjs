import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--tabs', 'https://www.youtube.com/watch?v=JGwWNGJdvx8,https://example.com'], 9377, true, 'profile-test3'); await sleep(10000)
console.log((await f.list()).map(t => t.url)); const y = await f.page('youtube.com'); console.log(await y.run(`({url:location.href,title:document.title,player:!!document.querySelector('#movie_player'),body:document.body?.innerText.slice(0,300)})`)); f.screen('logs/probe.png'); await f.close(); process.exit(0)
