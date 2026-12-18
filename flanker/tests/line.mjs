import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://en.wikipedia.org/wiki/Cloud']); await sleep(5000); const p = await f.page('wikipedia')
console.log('world sees:', JSON.stringify(await p.dock(`({native:typeof flankerNative,chromeWebview:typeof window.chrome?.webview,hide:typeof __flankerHide})`)), 'page sees:', JSON.stringify(await p.run(`({native:typeof flankerNative,wv:typeof chrome?.webview})`)))
await p.dock(`flankerNative('full|')`); await sleep(700); console.log('page only after a direct message:', await f.ui.run('S.onlyPage'), 'hidden', JSON.stringify(await p.dock('__flankerHidden()'))); await f.close(); process.exit(0)
