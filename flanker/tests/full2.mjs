import { execFileSync } from 'node:child_process'; import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--tabs', 'https://www.youtube.com/watch?v=JGwWNGJdvx8,https://example.com']); await sleep(9000); const y = await f.page('youtube.com/watch'), R = {}
const win = code => execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Windows.Forms; Add-Type 'using System;using System.Runtime.InteropServices;public static class Y{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);public struct R{public int L,T,Q,B;}}'; [void][Y]::SetProcessDPIAware(); $h=(Get-Process -Id ${f.app.pid}).MainWindowHandle; $r=New-Object Y+R; ${code}`]).toString().trim()
const rect = () => win(`[void][Y]::GetWindowRect($h,[ref]$r); "$($r.L),$($r.T) $($r.Q-$r.L)x$($r.B-$r.T)"`), key = k => win(`[Y]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [Y]::keybd_event(0x12,0,2,[UIntPtr]::Zero); [void][Y]::SetForegroundWindow($h); Start-Sleep -m 300; if([Y]::GetForegroundWindow() -eq $h){[System.Windows.Forms.SendKeys]::SendWait('${k}');'sent'}else{'not focused'}`)
const full = async () => ({ page: await y.run('!!document.fullscreenElement'), window: rect() })
const mon = win(`$s=[System.Windows.Forms.Screen]::FromHandle($h).Bounds; "$($s.X),$($s.Y) $($s.Width)x$($s.Height)"`); R.monitor = mon; R.normal = rect()
const btn = async () => { const b = await y.at('.ytp-fullscreen-button'); await y.click(b.x, b.y) }
try {
  await btn(); await sleep(1500); R['YouTube button'] = await full(); f.screen('logs/f1.png')
  await f.ui.mouse('mouseMoved', 10, 300); await sleep(900); R['sidebar while fullscreen'] = await f.ui.run('root.className') || 'closed'
  R['Esc key'] = key('{ESC}'); await sleep(1500); R['after Esc'] = await full(); f.screen('logs/f2.png')
  await y.click(500, 300); await sleep(300); key('f'); await sleep(1500); R["YouTube's f key"] = await full(); key('f'); await sleep(1500); R['f again'] = await full()
  key('{F11}'); await sleep(1200); R.F11 = { window: rect(), bar: await f.ui.run('document.hidden') }; f.screen('logs/f3.png'); key('{F11}'); await sleep(1200); R['F11 again'] = rect()
  await btn(); await sleep(1500); key('^{TAB}'); await sleep(1500); R['Ctrl+Tab while fullscreen'] = { window: rect(), tab: await f.ui.run('here().title') }
} catch (e) { R.fail = e.stack }
R.errors = f.ui.errors; console.log(JSON.stringify(R, null, 1)); await f.close(); process.exit(0)
