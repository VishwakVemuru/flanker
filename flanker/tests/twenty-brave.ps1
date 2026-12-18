# The same 20 real tabs in Brave (clean profile), measured the same way as Flanker and Chrome.
$root = Split-Path $PSScriptRoot; Set-Location $root
$urls = @('https://www.youtube.com/watch?v=JGwWNGJdvx8','https://en.wikipedia.org/wiki/Moon','https://www.theverge.com/','https://www.bbc.com/news','https://www.ndtv.com/','https://www.reddit.com/r/windows/','https://github.com/gorhill/uBlock','https://stackoverflow.com/questions','https://developer.mozilla.org/en-US/docs/Web/CSS','https://www.amazon.in/','https://www.imdb.com/chart/top/','https://www.espncricinfo.com/','https://timesofindia.indiatimes.com/','https://medium.com/','https://weather.com/','https://en.wikipedia.org/wiki/Mountain','https://www.cnn.com/','https://www.speedtest.net/','https://news.ycombinator.com/','https://example.com/')
function Get-Tree($id) { $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId; $ids = @($id); do { $n = $ids.Count; $ids += @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object { $_.ProcessId }) } while ($ids.Count -gt $n); $ids }
function Get-Use($p) { $ids = Get-Tree $p.Id; $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }; [pscustomobject]@{ ram = [math]::Round(($q | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB); commit = [math]::Round(($q | Measure-Object PrivateBytes -Sum).Sum / 1MB); procs = @($q).Count } }
Remove-Item -Recurse -Force "$root\profile-brave-20" -ErrorAction SilentlyContinue
$p = Start-Process 'C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe' -PassThru -ArgumentList (@("--user-data-dir=$root\profile-brave-20", '--no-first-run', '--no-default-browser-check', '--mute-audio', '--autoplay-policy=no-user-gesture-required', '--window-position=3560,120', '--window-size=1280,800') + $urls)
$t = @()
foreach ($s in 30, 60, 90, 120) { Start-Sleep 30; $m = Get-Use $p; $t += "$($s)s: $($m.ram) MB in use, $($m.commit) MB reserved, $($m.procs) processes" }
"== Brave"; $t
& taskkill /PID $p.Id /T /F | Out-Null
