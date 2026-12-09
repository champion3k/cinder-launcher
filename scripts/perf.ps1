# Measures launcher cold start (process start -> window title) and RAM.
$ErrorActionPreference = 'Stop'
$exe = "$env:LOCALAPPDATA\CINDER LAUNCHER\cinder-launcher.exe"

Get-Process | Where-Object { $_.ProcessName -like '*cinder*' -or $_.ProcessName -like 'local.cinderlauncher*' } | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2

$times = @()
for ($run = 1; $run -le 3; $run++) {
  $t0 = [System.Diagnostics.Stopwatch]::StartNew()
  Start-Process -FilePath $exe | Out-Null
  $seen = $false
  while ($t0.ElapsedMilliseconds -lt 8000) {
    Start-Sleep -Milliseconds 15
    $proc = Get-Process | Where-Object { $_.MainWindowTitle -eq 'CINDER LAUNCHER' } | Select-Object -First 1
    if ($proc) { $seen = $true; break }
  }
  $elapsed = $t0.ElapsedMilliseconds
  $times += $elapsed
  Write-Output ("run {0}: {1} ms (window seen: {2})" -f $run, $elapsed, $seen)
  Start-Sleep -Seconds 4
}

$proc = Get-Process | Where-Object { $_.MainWindowTitle -eq 'CINDER LAUNCHER' } | Select-Object -First 1
if ($proc) {
  $proc.Refresh()
  $ws = [Math]::Round($proc.WorkingSet64 / 1MB, 1)
  $priv = [Math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
  Write-Output ("RAM: working set {0} MB, private {1} MB" -f $ws, $priv)
  $children = Get-Process | Where-Object { $_.Parent -and $_.Parent.Id -eq $proc.Id }
  foreach ($child in $children) {
    $child.Refresh()
    Write-Output ("child {0}: WS {1} MB" -f $child.ProcessName, [Math]::Round($child.WorkingSet64 / 1MB, 1))
  }
}
$avg = [Math]::Round(($times | Measure-Object -Average).Average, 0)
Write-Output ("cold start average: {0} ms" -f $avg)
