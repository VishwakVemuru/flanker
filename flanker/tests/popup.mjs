import { execFileSync } from 'node:child_process'; import { launch, sleep } from './cdp2.mjs'
const R = {}, f = await launch(['--url', 'https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh'], 9431, true, 'profile-test3')
for (let i = 0; i < 40; i++) { if (await f.ui.run('location.href+document.readyState') === 'https://flanker.example/app.htmlcomplete') break; await sleep(250) }
await sleep(3000); await f.ui.run(`$('addext').click()`); for (let i = 0; i < 40 && !(await f.ui.run('exts.length')); i++) await sleep(500)
await f.ui.run(`chrome.webview.postMessage('go|https://example.com/')`); await sleep(3500)
await f.ui.run(`$('exts').firstChild.click()`); await sleep(3500)
const pop = (await f.list()).find(t => t.url.startsWith('chrome-extension'))
R.popupOpen = !!pop; R.popupUrl = pop?.url
if (pop) { const ws = new WebSocket(pop.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r); ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: 'document.body.innerText.slice(0,200)', returnByValue: true } })); R.popupText = await new Promise(r => ws.onmessage = m => r(JSON.parse(m.data).result?.result?.value)); ws.close() }
R.windows = execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type 'using System;using System.Runtime.InteropServices;public static class Q{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);public struct R{public int L,T,Q,B;}}'; [void][Q]::SetProcessDPIAware(); $p=[Q]::FindWindow('FlankerPopup',$null); $m=(Get-Process -Id ${f.app.pid}).MainWindowHandle; $r=New-Object Q+R; [void][Q]::GetWindowRect($p,[ref]$r); $a="popup $($r.L),$($r.T) $($r.Q-$r.L)x$($r.B-$r.T)"; [void][Q]::GetWindowRect($m,[ref]$r); "$a / main $($r.L),$($r.T) $($r.Q-$r.L)x$($r.B-$r.T)"`]).toString().trim()
f.screen('logs/pop1.png')
// click on the page: the popup should go away
await f.ui.run(`chrome.webview.postMessage('ready|')`); execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type 'using System;using System.Runtime.InteropServices;public static class Z{[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);}'; [void][Z]::SetForegroundWindow((Get-Process -Id ${f.app.pid}).MainWindowHandle)`]); await sleep(1200)
R.afterClickAway = (await f.list()).some(t => t.url.startsWith('chrome-extension')) ? 'still open' : 'closed'
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
