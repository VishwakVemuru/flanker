import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const R = {}, f = await launch(['--url', 'https://www.theverge.com/'], 9473, true, 'profile-test4'); await sleep(9000)
await f.ui.run(`$('shield').click()`); await sleep(600)
R.menu = await f.ui.run(`$('shieldp').innerText`); fs.writeFileSync('logs/sh1.png', Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); f.screen('logs/sh1s.png')
await f.ui.run(`document.querySelector('#shieldp .broke').click()`); await sleep(5000)
R.afterBroken = await f.ui.run(`$('shieldp').innerText`); R.note = fs.existsSync('profile-test4/broken-sites.txt') ? fs.readFileSync('profile-test4/broken-sites.txt', 'utf8').trim().split('\t')[1] : 'none'
await f.ui.run(`document.querySelector('#shieldp .swc').click()`); await sleep(6000); R.backOn = await f.ui.run(`$('shield').textContent`)
console.log(JSON.stringify(R, null, 1), JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
