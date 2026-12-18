import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://www.youtube.com/watch?v=JGwWNGJdvx8']); await sleep(9000); const y = await f.page('youtube.com/watch')
f.screen('logs/fs0.png')
// ask for fullscreen the way a click on YouTube's own button does
const r = await y.send('Runtime.evaluate', { expression: `document.querySelector('#movie_player').requestFullscreen().then(()=>'ok',e=>'refused: '+e.message)`, awaitPromise: true, userGesture: true, returnByValue: true }); console.log('page asked:', r.result?.value)
await sleep(1500); f.screen('logs/fs1.png'); console.log('inside the page:', JSON.stringify(await y.run('({full:!!document.fullscreenElement,w:innerWidth,h:innerHeight,screen:[screen.width,screen.height]})')), 'dock:', JSON.stringify(await y.dock('flankerTest.state')))
await f.ui.mouse('mouseMoved', 30, 300); await sleep(900); f.screen('logs/fs2.png')
await y.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }); await y.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }); await sleep(1200); f.screen('logs/fs3.png')
console.log('after Esc:', JSON.stringify(await y.run('({full:!!document.fullscreenElement,w:innerWidth,h:innerHeight})')))
await f.close(); process.exit(0)
