# 20 real tabs: Flanker (normal settings, 1 GB limit) and Chrome (clean profile), measured the same way.
$root = Split-Path $PSScriptRoot; Set-Location $root
$urls = @('https://www.youtube.com/watch?v=JGwWNGJdvx8','https://en.wikipedia.org/wiki/Moon','https://www.theverge.com/','https://www.bbc.com/news','https://www.ndtv.com/','https://www.reddit.com/r/windows/','https://github.com/gorhill/uBlock','https://stackoverflow.com/questions','https://developer.mozilla.org/en-US/docs/Web/CSS','https://www.amazon.in/','https://www.imdb.com/chart/top/','https://www.espncricinfo.com/','https://timesofindia.indiatimes.com/','https://medium.com/','https://weather.com/','https://en.wikipedia.org/wiki/Mountain','https://www.cnn.com/','https://www.speedtest.net/','https://news.ycombinator.com/','https://example.com/')
function Get-Tree($id) { $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId; $ids = @($id); do { $n = $ids.Count; $ids += @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object { $_.ProcessId }) } while ($ids.Count -gt $n); $ids }
function Get-Use($p) { $ids = Get-Tree $p.Id; $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }; [pscustomobject]@{ ram = [math]::Round(($q | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB); commit = [math]::Round(($q | Measure-Object PrivateBytes -Sum).Sum / 1MB); procs = @($q).Count } }
Remove-Item -Recurse -Force "$root\profile-20" -ErrorAction SilentlyContinue
$p = Start-Process "$root\target\release\flanker.exe" -PassThru -ArgumentList '--mute','--profile','profile-20','--tabs',($urls -join ',')
$peak = 0
foreach ($s in 1..12) { Start-Sleep 10; $m = Get-Use $p; if ($m.ram -gt $peak) { $peak = $m.ram }; "$($s*10)s: $($m.ram) MB in use, $($m.procs) processes" }
"peak: $peak MB"
& taskkill /PID $p.Id /T /F | Out-Null
