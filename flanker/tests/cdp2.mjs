// Attaches to both layers of a test copy of Flanker: our interface and any tab.
import fs from 'node:fs'; import { spawn, execFileSync } from 'node:child_process'
export const sleep = ms => new Promise(r => setTimeout(r, ms))
async function attach(t) {
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r, no) => { ws.onopen = r; ws.onerror = () => no(new Error('cannot attach to ' + t.url)); setTimeout(() => no(new Error('attach timed out: ' + t.url)), 10000) }); let id = 0; const wait = new Map(), worlds = new Map(), errors = []
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { wait.get(d.id)?.(d.result ?? { error: d.error }); wait.delete(d.id) } else if (d.method === 'Runtime.executionContextCreated') { const c = d.params.context; if (c.name === 'flanker') worlds.set(c.auxData.frameId, c.id) } else if (d.method === 'Runtime.exceptionThrown') errors.push((d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text).slice(0, 220)) }
  const send = (method, params = {}) => new Promise(r => { wait.set(++id, r); setTimeout(() => r({ error: 'timeout ' + method }), 25000); ws.send(JSON.stringify({ id, method, params })) })
  await send('Page.enable'); await send('Runtime.enable')
  const run = async (expression, ctx) => { const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true, ...(ctx ? { contextId: ctx } : {}) }); return r.error ? r : r.exceptionDetails ? { error: r.exceptionDetails.exception?.description?.slice(0, 250) ?? r.exceptionDetails.text } : r.result?.value }
  const dock = async e => { const f = (await send('Page.getFrameTree')).frameTree?.frame?.id; return worlds.has(f) ? run(e, worlds.get(f)) : { error: 'no world' } }
  const mouse = (type, x, y, o = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'none', ...o })
  const click = async (x, y, button = 'left') => { await mouse('mouseMoved', x, y); await mouse('mousePressed', x, y, { button, clickCount: 1 }); await mouse('mouseReleased', x, y, { button, clickCount: 1 }) }
  const at = async q => run(`(()=>{const b=document.querySelector(${JSON.stringify(q)})?.getBoundingClientRect();return b?{x:b.x+b.width/2,y:b.y+b.height/2,w:b.width,h:b.height}:null})()`)
  return { t, send, run, dock, mouse, click, at, errors, close: () => ws.close() }
}
// WebView2 helpers can outlive a killed test copy; stop the ones using this test folder
export const sweep = profile => { try { execFileSync('powershell', ['-NoProfile', '-Command', `for ($i = 0; $i -lt 20; $i++) { $l = @(Get-CimInstance Win32_Process | ? { $_.CommandLine -like '*${profile}*' -and $_.ProcessId -ne $PID }); if (!$l.Count) { break }; $l | % { Stop-Process -Id $_.ProcessId -Force -EA SilentlyContinue }; Start-Sleep -m 400 }`], { stdio: 'ignore' }) } catch {} }
export async function launch(args = [], port = 9377, fresh = true, profile = 'profile-test2') {
  // helpers of a test copy that was killed can still be starting up; keep clearing until the folder is free
  for (let i = 0; ; i++) { sweep(profile); await sleep(800); try { if (fresh) fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); break } catch (e) { if (i > 8) throw e } }
  const app = spawn('target/release/flanker.exe', ['--debug-port', String(port), '--mute', '--profile', profile, ...(process.env.SHOW ? [] : ['--offscreen']), ...args], { stdio: 'ignore' })
  const list = async () => { try { return (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter(t => t.type === 'page') } catch { return [] } }
  let l; for (let i = 0; i < 80; i++) { await sleep(250); l = await list(); if (l.some(t => t.url.startsWith('https://flanker.example'))) break }
  const ui = await attach(l.find(t => t.url.startsWith('https://flanker.example')))
  const page = async match => { for (let i = 0; i < 40; i++) { const t = (await list()).find(t => !t.url.startsWith('https://flanker.example') && t.url.includes(match)); if (t) return attach(t); await sleep(250) } throw new Error('no page ' + match) }
  // what is really on the monitor, only inside our own window
  const screen = file => execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Drawing; Add-Type 'using System;using System.Runtime.InteropServices;public static class Z{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);public struct R{public int L,T,Q,B;}}'; [void][Z]::SetProcessDPIAware(); $h=(Get-Process -Id ${app.pid}).MainWindowHandle; [void][Z]::SetForegroundWindow($h); $r=New-Object Z+R; [void][Z]::GetWindowRect($h,[ref]$r); $b=New-Object Drawing.Bitmap ($r.Q-$r.L),($r.B-$r.T); $g=[Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.L,$r.T,0,0,$b.Size); $b.Save('${file}')`])
  return { app, ui, page, list, screen, close: async () => { try { execFileSync('taskkill', ['/PID', String(app.pid), '/T', '/F'], { stdio: 'ignore' }) } catch {} await sleep(800); sweep(profile) } }
}
