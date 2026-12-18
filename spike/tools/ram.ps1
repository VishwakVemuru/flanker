# Sum memory over each browser's whole process tree, same pages, clean profiles.
param([int]$Settle = 45, [int]$Rounds = 2)
$root = Split-Path $PSScriptRoot; Set-Location $root
$flags = '--no-first-run','--no-default-browser-check','--mute-audio','--autoplay-policy=no-user-gesture-required','--window-position=3480,40','--window-size=1280,800'
$wiki='https://en.wikipedia.org/wiki/Web_browser'; $news='https://www.theverge.com/'; $yt='https://www.youtube.com/watch?v=arj7oStGLkU'
$scen = [ordered]@{ '1 tab: Wikipedia'=@($wiki); '1 tab: news site'=@($news); '2 tabs: YouTube + news'=@($yt,$news) }
$apps = [ordered]@{
  ours   = { param($u) Start-Process "$root\target\release\view.exe" -PassThru -ArgumentList '--block','on','--profile','profile-ram-ours','--log','logs/ram.jsonl','--hold',($u -join ',') }
  chrome = { param($u) Start-Process 'C:\Program Files\Google\Chrome\Application\chrome.exe' -PassThru -ArgumentList (@("--user-data-dir=$root\profile-ram-chrome") + $flags + $u) }
  brave  = { param($u) Start-Process 'C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe' -PassThru -ArgumentList (@("--user-data-dir=$root\profile-brave") + $flags + $u) }
}
function Get-Tree($rootPid) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = @($rootPid); do { $n = $ids.Count; $ids += @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object { $_.ProcessId }) } while ($ids.Count -gt $n)
  $ids
}
function Measure-Run($app, $urls, $settle) {
  $p = & $apps[$app] $urls; Start-Sleep $settle
  $s = 1..3 | ForEach-Object {
    $ids = Get-Tree $p.Id
    $q = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
    [pscustomobject]@{ ws=($q | Measure-Object WorkingSetPrivate -Sum).Sum/1MB; commit=($q | Measure-Object PrivateBytes -Sum).Sum/1MB; n=@($q).Count }; Start-Sleep 2 }
  & taskkill /PID $p.Id /T /F | Out-Null; Start-Sleep 3
  $s | Sort-Object ws | Select-Object -Index 1
}
foreach ($a in $apps.Keys) { [void](Measure-Run $a @($wiki) 40) }   # warm-up, discarded
$out = foreach ($r in 1..$Rounds) { foreach ($k in $scen.Keys) { foreach ($a in $apps.Keys) {
  $m = Measure-Run $a $scen[$k] $Settle
  [pscustomobject]@{ Scenario=$k; Browser=$a; Round=$r; RamMB=[math]::Round($m.ws); CommitMB=[math]::Round($m.commit); Procs=$m.n } } } }
$out | Sort-Object Scenario, Browser, Round | Format-Table -AutoSize | Out-String -Width 120
$out | ConvertTo-Json | Out-File logs\ram.json -Encoding utf8
