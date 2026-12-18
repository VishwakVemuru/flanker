# Memory of Flanker's whole process tree, adding one part at a time. Same pages, same clean profile.
param([int]$Settle = 28, [int]$Rounds = 2)
$root = Split-Path $PSScriptRoot; Set-Location $root
$pages = [ordered]@{ Wikipedia = 'https://en.wikipedia.org/wiki/Web_browser'; 'YouTube video' = 'https://www.youtube.com/watch?v=JGwWNGJdvx8' }
$kinds = [ordered]@{ '1 page only' = @('--no-bar', '--no-dock'); '2 + top bar' = @('--no-dock'); '3 + frosted glass' = @('--glass', 'blur'); '4 + Liquid Glass' = @('--glass', 'lens') }
function Get-Tree($id) { $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId; $ids = @($id); do { $n = $ids.Count; $ids += @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object { $_.ProcessId }) } while ($ids.Count -gt $n); $ids }
function Measure-Run($kind, $url, $settle) {
  $p = Start-Process "$root\target\release\flanker.exe" -PassThru -ArgumentList (@('--mute', '--profile', 'profile-ram', '--url', $url) + $kinds[$kind]); Start-Sleep $settle
  $s = 1..3 | ForEach-Object { $ids = Get-Tree $p.Id
    $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
    $g = Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue | Where-Object { $ids -contains [int]($_.Name -replace '^pid_(\d+)_.*', '$1') }
    [pscustomobject]@{ ram = ($q | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB; gpu = (($g | Measure-Object DedicatedUsage -Sum).Sum + ($g | Measure-Object SharedUsage -Sum).Sum) / 1MB; n = @($q).Count }; Start-Sleep 2 }
  & taskkill /PID $p.Id /T /F | Out-Null; Start-Sleep 2; $s | Sort-Object ram | Select-Object -Index 1 }
[void](Measure-Run '4 + Liquid Glass' $pages['YouTube video'] 25)
$out = foreach ($r in 1..$Rounds) { foreach ($k in $pages.Keys) { foreach ($a in $kinds.Keys) { $m = Measure-Run $a $pages[$k] $Settle; [pscustomobject]@{ Page = $k; Parts = $a; Round = $r; RamMB = [math]::Round($m.ram); GpuMB = [math]::Round($m.gpu); Procs = $m.n } } } }
$out | Sort-Object Page, Parts, Round | Format-Table -AutoSize | Out-String -Width 120
