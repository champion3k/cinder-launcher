# Captures app screenshots for the README (UIA window lookup).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class ShotPages2 {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
'@

$pages = @(
  @{ name = 'home'; target = 'home'; wait = 1400 },
  @{ name = 'search'; target = 'search'; wait = 2800 },
  @{ name = 'settings'; target = 'settings'; wait = 1400 },
  @{ name = 'bedrock'; target = 'bedrock'; wait = 1600 },
  @{ name = 'accounts'; target = 'accounts'; wait = 1400 }
)

function Find-AppWindow {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $condition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::NameProperty, 'CINDER LAUNCHER')
  $found = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $condition)
  foreach ($element in $found) {
    $handle = $element.Current.NativeWindowHandle
    if ($handle -ne 0) { return $handle }
  }
  return [IntPtr]::Zero
}

foreach ($pageInfo in $pages) {
  node scripts\nav.mjs $pageInfo.target $pageInfo.wait | Out-Null
  Start-Sleep -Milliseconds 300
  $hWnd = Find-AppWindow
  if ($hWnd -eq [IntPtr]::Zero) { Write-Output "no window for $($pageInfo.name)"; continue }
  [ShotPages2]::ShowWindow($hWnd, 9) | Out-Null
  [ShotPages2]::SetForegroundWindow($hWnd) | Out-Null
  Start-Sleep -Milliseconds 500
  $r = New-Object ShotPages2+RECT
  [ShotPages2]::GetWindowRect($hWnd, [ref]$r) | Out-Null
  $w = $r.Right - $r.Left
  $h = $r.Bottom - $r.Top
  $bmp = New-Object System.Drawing.Bitmap($w, $h)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  $ok = [ShotPages2]::PrintWindow($hWnd, $hdc, 2)
  $g.ReleaseHdc($hdc)
  New-Item -ItemType Directory -Force -Path 'docs\screenshots' | Out-Null
  $path = "docs\screenshots\$($pageInfo.name).png"
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
  Write-Output ("{0}: ok={1} {2}x{3}" -f $path, $ok, $w, $h)
}
