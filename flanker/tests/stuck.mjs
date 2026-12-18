import { execFileSync } from 'node:child_process'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://en.wikipedia.org/wiki/Su-27'], 9480, true, 'profile-test3'); await sleep(5000)
const W = code => execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type 'using System;using System.Runtime.InteropServices;public static class Y{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);public struct R{public int L,T,Q,B;}}'; [void][Y]::SetProcessDPIAware(); $h=(Get-Process -Id ${f.app.pid}).MainWindowHandle; $r=New-Object Y+R; [void][Y]::GetWindowRect($h,[ref]$r); ${code}`]).toString().trim()
W('[void][Y]::SetForegroundWindow($h); [void][Y]::SetCursorPos($r.L+30,$r.T+300)'); await sleep(300)
// open the sidebar the way hovering does, then put the pointer over the website without our layer seeing it leave
await f.ui.run('enter()'); await sleep(1500)
const opened = await f.ui.run(`root.className`)
W('[void][Y]::SetCursorPos($r.L+700,$r.T+400)'); await sleep(1500)
console.log(JSON.stringify({ whileOpen: opened, afterPointerOverWebsite: await f.ui.run(`root.className`) || '(closed)' })); await f.close(); process.exit(0)
