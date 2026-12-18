import { spawn, execFileSync } from 'node:child_process'; import { sleep } from './cdp2.mjs'
const [exe, profile] = process.argv.slice(2), port = 9450
const app = spawn(exe, ['--debug-port', String(port), '--mute', '--profile', profile, '--url', 'https://www.theverge.com/'], { stdio: 'ignore' })
const list = async () => { try { return await (await fetch(`http://127.0.0.1:${port}/json`)).json() } catch { return [] } }
let ui; for (let i = 0; i < 60 && !ui; i++) { await sleep(500); ui = (await list()).find(t => t.url.startsWith('https://flanker.example')) }
await sleep(12000)
const ws = new WebSocket(ui.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r)
const ev = e => new Promise(r => { ws.onmessage = m => r(JSON.parse(m.data).result?.result?.value); ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: e, returnByValue: true } })) })
console.log(JSON.stringify({ uiLoaded: await ev(`typeof S === 'object' && S.tabs.length`), page: await ev('here()?.title'), adsBlocked: await ev('S.blocked'), shield: await ev(`$('shield').textContent`) }))
execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }); process.exit(0)
