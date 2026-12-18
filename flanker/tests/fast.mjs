import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch([], 9463, false, 'profile-test3'); const t0 = Date.now()
for (let i = 0; i < 60; i++) { const r = await f.ui.run(`(document.querySelector('#start .bg.on')?.style.backgroundImage || '') + '|' + document.readyState`); if (typeof r === 'string' && r.startsWith('url')) { console.log('photo set', Date.now() - t0, 'ms after the interface answered'); break } await sleep(50) }
fs.writeFileSync('logs/fast.png', Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); await f.close(); process.exit(0)
