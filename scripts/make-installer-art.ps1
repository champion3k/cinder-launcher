# Generates branded NSIS installer bitmaps (header 150x57, sidebar 164x314).
# Output: build/installer/header.bmp, build/installer/sidebar.bmp

Add-Type -AssemblyName System.Drawing

function New-BrandBitmap {
  param(
    [int]$Width,
    [int]$Height,
    [string]$Path,
    [string]$TopText,
    [string]$SubText,
    [string]$FooterText
  )

  $bitmap = New-Object System.Drawing.Bitmap($Width, $Height, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($bitmap)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

  # vertical gradient background
  $rect = New-Object System.Drawing.Rectangle(0, 0, $Width, $Height)
  $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    $rect,
    [System.Drawing.Color]::FromArgb(255, 15, 11, 9),
    [System.Drawing.Color]::FromArgb(255, 43, 25, 16),
    90
  )
  $g.FillRectangle($brush, $rect)

  # ember glow blob
  $glow = New-Object System.Drawing.Drawing2D.GraphicsPath
  $glow.AddEllipse($Width * 0.1, $Height * 0.18, $Width * 0.95, $Height * 0.75)
  $glowBrush = New-Object System.Drawing.Drawing2D.PathGradientBrush($glow)
  $glowBrush.CenterColor = [System.Drawing.Color]::FromArgb(160, 226, 89, 31)
  $glowBrush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 226, 89, 31))
  $g.FillPath($glowBrush, $glow)

  # pixel sparks
  $sparks = @(
    @(18, 40, 4), @(30, 22, 3), @(46, 58, 3), @(64, 12, 4), @(88, 74, 3),
    @(104, 30, 3), @(126, 66, 4), @(140, 18, 3), @(148, 96, 3), @(24, 120, 4),
    @(70, 150, 3), @(112, 170, 4), @(40, 210, 3), @(130, 230, 4), @(90, 250, 3),
    @(20, 260, 3), @(58, 290, 4), @(120, 300, 3)
  )
  foreach ($spark in $sparks) {
    if ($spark[1] + $spark[2] -gt $Height) { continue }
    $colors = @(
      [System.Drawing.Color]::FromArgb(255, 255, 146, 89),
      [System.Drawing.Color]::FromArgb(255, 226, 89, 31),
      [System.Drawing.Color]::FromArgb(255, 122, 39, 8),
      [System.Drawing.Color]::FromArgb(255, 234, 135, 94)
    )
    $color = $colors[($spark[0] + $spark[1]) % $colors.Length]
    $solid = New-Object System.Drawing.SolidBrush($color)
    $g.FillRectangle($solid, $spark[0], $spark[1], $spark[2], $spark[2])
    $solid.Dispose()
  }

  # rounded logo tile with letter C
  $tile = 44
  $tileX = [int](($Width - $tile) / 2)
  $tileY = [int]($Height * 0.30)
  if ($TopText) { $tileY = [int]($Height * 0.34) }
  $tileRect = New-Object System.Drawing.Rectangle($tileX, $tileY, $tile, $tile)
  $tileBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    $tileRect,
    [System.Drawing.Color]::FromArgb(255, 255, 146, 89),
    [System.Drawing.Color]::FromArgb(255, 122, 39, 8),
    45
  )
  $tilePath = New-Object System.Drawing.Drawing2D.GraphicsPath
  $radius = 10
  $tilePath.AddArc($tileRect.X, $tileRect.Y, $radius * 2, $radius * 2, 180, 90)
  $tilePath.AddArc($tileRect.Right - $radius * 2, $tileRect.Y, $radius * 2, $radius * 2, 270, 90)
  $tilePath.AddArc($tileRect.Right - $radius * 2, $tileRect.Bottom - $radius * 2, $radius * 2, $radius * 2, 0, 90)
  $tilePath.AddArc($tileRect.X, $tileRect.Bottom - $radius * 2, $radius * 2, $radius * 2, 90, 90)
  $tilePath.CloseFigure()
  $g.FillPath($tileBrush, $tilePath)

  $font = New-Object System.Drawing.Font('Segoe UI', [float]($tile * 0.52), [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
  $textBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 22, 11, 6))
  $size = $g.MeasureString('C', $font)
  $g.DrawString('C', $font, $textBrush, $tileX + ($tile - $size.Width) / 2, $tileY + ($tile - $size.Height) / 2 + 1)

  $textColor = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(235, 242, 231, 222))
  if ($TopText) {
    $smallFont = New-Object System.Drawing.Font('Segoe UI', 11, [System.Drawing.FontStyle]::Bold)
    $smallSize = $g.MeasureString($TopText, $smallFont)
    $g.DrawString($TopText, $smallFont, $textColor, ($Width - $smallSize.Width) / 2, [int]($Height * 0.06))
    if ($SubText) {
      $tinyFont = New-Object System.Drawing.Font('Segoe UI', 7.5)
      $tinyBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(190, 190, 170, 158))
      $tinySize = $g.MeasureString($SubText, $tinyFont)
      $g.DrawString($SubText, $tinyFont, $tinyBrush, ($Width - $tinySize.Width) / 2, [int]($Height * 0.06) + 15)
    }
  }

  if ($FooterText) {
    $tinyFont = New-Object System.Drawing.Font('Segoe UI', 8)
    $tinyBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(170, 190, 170, 158))
    $tinySize = $g.MeasureString($FooterText, $tinyFont)
    $g.DrawString($FooterText, $tinyFont, $tinyBrush, ($Width - $tinySize.Width) / 2, $Height - 22)
  }

  $g.Dispose()
  $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Bmp)
  $bitmap.Dispose()
  Write-Output "saved $Path"
}

$outDir = Join-Path $PSScriptRoot '..\build\installer'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
New-BrandBitmap -Width 150 -Height 57 -Path (Join-Path $outDir 'header.bmp')
New-BrandBitmap -Width 164 -Height 314 -Path (Join-Path $outDir 'sidebar.bmp') -TopText 'CINDER' -SubText 'LAUNCHER' -FooterText 'v2.6.0 · Rust + Tauri'
