// Drives a test copy of Flanker (started with --debug-port) over the DevTools protocol.
import fs from 'node:fs'; import { spawn } from 'node:child_process'
export const sleep = ms => new Promise(r => setTimeout(r, ms))
export async function launch(args = [], port = 9377) {
  const app = spawn('target/release/flanker.exe', ['--debug-port', String(port), '--mute', '--profile', 'profile-test', ...args], { stdio: 'ignore' })
  let list; for (let i = 0; i < 80; i++) { await sleep(250); try { list = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); if (list.some(t => t.type === 'page' && /^http/.test(t.url))) break } catch {} }
  const page = list.find(t => t.type === 'page' && /^http/.test(t.url)), ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r)
  let id = 0; const wait = new Map(), worlds = new Map(), errors = []
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { wait.get(d.id)?.(d.result ?? { error: d.error }); wait.delete(d.id) }
    else if (d.method === 'Runtime.executionContextCreated') { const c = d.params.context; if (c.name === 'flanker') worlds.set(c.auxData.frameId, c.id) } else if (d.method === 'Runtime.executionContextsCleared') worlds.clear()
    else if (d.method === 'Runtime.exceptionThrown') { const x = d.params.exceptionDetails, t = x.exception?.description ?? x.text; if (/flanker|lens|dock/i.test(t) || worlds.size && [...worlds.values()].includes(x.executionContextId)) errors.push(t.slice(0, 300)) } else if (d.method === 'Log.entryAdded') { const t = d.params.entry.text; if (/Content Security Policy|Refused/.test(t) && /data:/.test(t)) errors.push('CSP ' + t.slice(0, 160)) } }
  const send = (method, params = {}) => new Promise(r => { wait.set(++id, r); setTimeout(() => r({ error: 'timeout ' + method }), 40000); ws.send(JSON.stringify({ id, method, params })) })
  for (const d of ['Page', 'Runtime', 'Log']) await send(d + '.enable')
  const run = async (expression, ctx) => { const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true, ...(ctx ? { contextId: ctx } : {}) }); return r.error ? r : r.exceptionDetails ? { error: r.exceptionDetails.exception?.description?.slice(0, 200) ?? r.exceptionDetails.text } : r.result?.value }
  const top = async () => { const f = (await send('Page.getFrameTree')).frameTree?.frame?.id; return worlds.get(f) }
  const dock = async e => { const c = await top(); return c ? run(e, c) : { error: 'no toolbar world' } }
  const shot = async (file, clip) => { const r = await send('Page.captureScreenshot', { format: 'png', ...(clip ? { clip: { ...clip, scale: clip.scale ?? 1 } } : {}) }); if (r.data) fs.writeFileSync(file, Buffer.from(r.data, 'base64')); return r.error ?? 'ok' }
  return { app, send, run, dock, shot, errors, go: async (u, ms = 7000) => { await send('Page.navigate', { url: u }); await sleep(ms) }, close: async () => { app.kill(); await sleep(600) } }
}
