import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://en.wikipedia.org/wiki/Cloud']); await sleep(5000); const p = await f.page('wikipedia'), d = await p.dock('flankerTest.state')
await p.click(d.x + 90, d.y + 30); await sleep(1800); console.log('toolbar is back:', JSON.stringify(await p.dock('({w:flankerTest.state.w,open:flankerTest.state.open})')))
await p.click(d.x + 32, d.y + 30); await sleep(600); await p.send('Input.insertText', { text: 'weather' }); for (const type of ['keyDown', 'keyUp']) await p.send('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await sleep(500); console.log('find selected:', await p.run('getSelection().toString()')); f.screen('logs/find.png'); await f.close(); process.exit(0)
