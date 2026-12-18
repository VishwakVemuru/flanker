// Opening local files: on the command line, typed in the address bar, dropped on our layer, from the downloads list, and handed over by a second launch.
import fs from 'node:fs'; import path from 'node:path'; import { spawn } from 'node:child_process'; import { launch, sleep } from './cdp2.mjs'
const F = n => path.resolve('logs/files', n), R = {}
fs.rmSync('profile-test3', { recursive: true, force: true }); fs.mkdirSync('profile-test3', { recursive: true })
fs.writeFileSync('profile-test3/downloads.json', JSON.stringify([{ path: F('report one.pdf'), url: 'http://x/report.pdf', size: 600, when: 1 }, { path: F('tool.exe'), url: 'http://x/tool.exe', size: 2, when: 2 }]))
const f = await launch(['--single-test', F('report one.pdf'), F('page.html')], 9401, false, 'profile-test3'); await sleep(3500)
const tabs = async () => (await f.list()).filter(t => !t.url.startsWith('https://flanker.example')).map(t => decodeURI(t.url.replace('file:///', '')))
R.commandLine = await tabs()
R.pdfViewer = (await f.list()).some(t => t.url.endsWith('report%20one.pdf'))
await f.ui.run(`chrome.webview.postMessage('go|"${F('pic.svg').replace(/\\/g, '\\\\')}"')`); await sleep(1500); R.typedPath = (await tabs()).at(-1)
await f.ui.send('Page.navigate', { url: 'file:///' + F('my notes.txt').replace(/\\/g, '/') }); await sleep(1500)
await f.ui.send('Page.navigate', { url: 'file:///' + F('tool.exe').replace(/\\/g, '/') }); await sleep(800)
await f.ui.send('Page.navigate', { url: 'https://example.com/' }); await sleep(1500)
R.droppedOnBar = await tabs(); R.uiStillHome = await f.ui.run('location.href')
await f.ui.run(`window.dl=[];chrome.webview.addEventListener('message',e=>{if(e.data.downloads)dl=e.data.downloads})`); await f.ui.run(`chrome.webview.postMessage('ready|')`); await sleep(800)
const ids = await f.ui.run('dl.map(d=>d.id+":"+d.name)'); R.downloadsList = ids
const pdf = (ids || []).find(x => x.includes('pdf'))?.split(':')[0]; await f.ui.run(`chrome.webview.postMessage('dl|open:${pdf}')`); await sleep(1500); R.openedFromDownloads = (await f.ui.run('S.tabs.map(t=>decodeURI(t.url).split("/").pop())'))
const second = spawn('target/release/flanker.exe', ['--single-test', '--profile', 'profile-test4', F('data.json')], { stdio: 'ignore' }); const code = await new Promise(r => second.on('exit', r)); await sleep(1500)
R.secondLaunch = { exitedQuickly: code === 0, tabs: (await f.ui.run('S.tabs.map(t=>decodeURI(t.url).split("/").pop())')), active: await f.ui.run('decodeURI(here().url).split("/").pop()') }
R.uiErrors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
