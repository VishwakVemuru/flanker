// Same test as view.rs, but in installed Brave with a throwaway profile, driven over CDP.
import fs from 'node:fs'; import path from 'node:path'; import { spawn } from 'node:child_process'
const [urlsFile, secsArg, logFile] = process.argv.slice(2), secs = +secsArg
const profile = path.resolve('profile-brave'), sleep = ms => new Promise(r => setTimeout(r, ms))
fs.mkdirSync(profile, { recursive: true }); fs.rmSync(path.join(profile, 'DevToolsActivePort'), { force: true })
spawn('C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe', [`--user-data-dir=${profile}`, '--remote-debugging-port=0', '--no-first-run', '--no-default-browser-check', '--mute-audio', '--autoplay-policy=no-user-gesture-required', '--window-position=3560,120', '--window-size=1280,800', 'about:blank'], { stdio: 'ignore' })
let port; for (let i = 0; i < 60 && !port; i++) { await sleep(500); try { port = fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split('\n')[0] } catch {} }
const tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === 'page')
const ws = new WebSocket(tab.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r)
let id = 0; const wait = new Map(); ws.onmessage = m => { const d = JSON.parse(m.data); wait.get(d.id)?.(d.result); wait.delete(d.id) }
const send = (method, params = {}) => new Promise(r => { wait.set(++id, r); ws.send(JSON.stringify({ id, method, params })); setTimeout(() => r(null), 8000) })
const ev = async e => (await send('Runtime.evaluate', { expression: e, returnByValue: true, awaitPromise: true }))?.result?.value
// Ready only once Brave's filter lists have been downloaded into the new profile
const lists = () => { let n = 0; for (const f of fs.readdirSync(profile, { recursive: true })) if (/(^|[\\/])(list\.txt|resources\.json)$/.test(f)) n++; return n }
let n = 0, stable = 0; for (let i = 0; i < 90; i++) { const c = lists(); stable = c >= 3 && c === n ? stable + 1 : 0; n = c; if (stable >= 10) break; await sleep(2000) }
console.log('brave filter components on disk:', n)
const probe = fs.readFileSync('src/probe.js', 'utf8'), log = fs.createWriteStream(logFile)
await send('Page.navigate', { url: 'https://www.youtube.com/' }); await sleep(8000)
console.log('doubleclick blocked in Brave:', await ev("fetch('https://googleads.g.doubleclick.net/pagead/id',{mode:'no-cors'}).then(()=>false,()=>true)"))
for (const url of fs.readFileSync(urlsFile, 'utf8').split('\n').map(s => s.trim()).filter(Boolean)) {
  await send('Page.navigate', { url }); const t0 = Date.now(); let ad = 0, sought = false, s = {}; const fields = new Set()
  while (Date.now() - t0 < secs * 1000) {
    await sleep(1000); s = await ev(probe) ?? {}
    if (s.adShowing) ad++; for (const f of [...(s.initialAdFields ?? []), ...(s.liveAdFields ?? [])]) fields.add(f)
    log.write(JSON.stringify({ at: Math.round((Date.now() - t0) / 1000), state: s }) + '\n')
    if (!sought && Date.now() - t0 > secs * 500 && !s.adShowing && s.dur > 0) { sought = true; await ev("(()=>{const v=document.querySelector('video');v.currentTime=v.duration/2;v.play()})()") }
  }
  const sum = JSON.stringify({ summary: url, adSeconds: ad, adFields: [...fields], pageAds: s.pageAds, playability: s.playability, reason: s.reason, enforcement: s.enforcement, t: s.t, dur: s.dur, title: s.title })
  console.log(sum); log.write(sum + '\n')
}
await send('Browser.close'); process.exit(0)
