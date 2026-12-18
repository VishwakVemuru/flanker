import fs from 'node:fs'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://example.com/', '--pin'], 9432, false, 'profile-test3'); await sleep(4500)
await f.ui.run(`$('toext').click()`); await sleep(1500)
fs.writeFileSync('logs/x1.png', Buffer.from((await f.ui.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); console.log(JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
