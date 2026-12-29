<#
.SYNOPSIS
  Compares size, time to first window and idle memory of PXStudio and PXTOOL on Windows.

.DESCRIPTION
  As scripts/bench-macos.sh does on macOS. Each app is a package folder or a release .zip (unpacked into %TEMP%).
  - Size: the unpacked folder, its DLLs, the main executable, and the download (.zip, installer) when given.
  - First window: from starting the process until it has a top-level window (Process.MainWindowHandle),
    after one discarded warm-up run (the first start of a new executable is slower: Defender scans it).
  - Idle memory: 6 s after the start, nothing captured: the working set (Windows' RSS) and private bytes.
  Both run with PATH set to Windows' folders only, so neither finds DLLs of a development machine.
  Quit both apps first: PXStudio is single-instance.

.EXAMPLE
  scripts\bench-windows.ps1
  scripts\bench-windows.ps1 -PXTool D:\ap\DSView\PXTOOL-1.0.0-win64.zip -Runs 5
#>
[CmdletBinding()]
param(
  [string]$PXStudio,
  [string]$PXTool,
  [int]$Runs = 5
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $PXStudio) { $PXStudio = Join-Path $repo '.nsh\out\PXStudio' }
if (-not $PXTool) { $PXTool = Join-Path (Split-Path -Parent $repo) 'DSView\PXTOOL-1.0.0-win64.zip' }

function Unpacked($path, $name) {
  if ((Get-Item $path).PSIsContainer) { return $path }
  $dir = Join-Path $env:TEMP "pxstudio-bench-$name"
  if (-not (Test-Path $dir)) { Expand-Archive $path -DestinationPath $dir }
  # A zip with one top folder: that folder.
  $inside = @(Get-ChildItem $dir)
  if ($inside.Count -eq 1 -and $inside[0].PSIsContainer) { return $inside[0].FullName }
  $dir
}
function Mb($bytes) { '{0:N1}' -f ($bytes / 1MB) }
function Median($values) { $s = @($values | Sort-Object); if ($s.Count % 2) { $s[[int][math]::Floor($s.Count / 2)] } else { ($s[$s.Count / 2 - 1] + $s[$s.Count / 2]) / 2 } }

$apps = @(
  @{ Name = 'PXTOOL'; Source = $PXTool; Exe = 'PXTOOL.exe'; Download = $(if ($PXTool -like '*.zip') { $PXTool }) },
  @{ Name = 'PXStudio'; Source = $PXStudio; Exe = 'PXStudio.exe'; Download = (Join-Path (Split-Path -Parent $PXStudio) 'PXStudio.zip'); Installer = (Join-Path (Split-Path -Parent $PXStudio) 'PXStudio-setup.exe') }
)
$results = @()
foreach ($app in $apps) {
  if (-not (Test-Path $app.Source)) { Write-Warning "skip $($app.Name): $($app.Source) not found"; continue }
  $dir = Unpacked $app.Source $app.Name
  $exe = Get-ChildItem $dir -Recurse -Filter $app.Exe | Select-Object -First 1
  if (-not $exe) { Write-Warning "skip $($app.Name): no $($app.Exe) in $dir"; continue }
  if (Get-Process ([IO.Path]::GetFileNameWithoutExtension($app.Exe)) -ErrorAction SilentlyContinue) { throw "$($app.Name) is running: quit it first" }

  $files = Get-ChildItem $dir -Recurse -File
  $size = @{
    Total = ($files | Measure-Object Length -Sum).Sum
    Dlls = ($files | Where-Object Extension -eq '.dll' | Measure-Object Length -Sum).Sum
    DllCount = @($files | Where-Object Extension -eq '.dll').Count
    Exe = $exe.Length
    Zip = $(if ($app.Download -and (Test-Path $app.Download)) { (Get-Item $app.Download).Length })
    Installer = $(if ($app.Installer -and (Test-Path $app.Installer)) { (Get-Item $app.Installer).Length })
  }
  Write-Host "== $($app.Name): $($exe.FullName)"
  Write-Host ("size: {0} MB unpacked, {1} DLLs {2} MB, {3} {4} MB" -f (Mb $size.Total), $size.DllCount, (Mb $size.Dlls), $app.Exe, (Mb $size.Exe))

  $starts = @(); $ws = @(); $private = @()
  for ($i = 0; $i -le $Runs; $i++) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo -ArgumentList $exe.FullName
    $psi.UseShellExecute = $false
    $psi.WorkingDirectory = $exe.DirectoryName
    $psi.EnvironmentVariables['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\Wbem"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $p = [System.Diagnostics.Process]::Start($psi)
    $first = $null
    while ($clock.Elapsed.TotalSeconds -lt 30) {
      $p.Refresh()
      if ($p.HasExited) { break }
      if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $first = $clock.Elapsed.TotalSeconds; break }
      Start-Sleep -Milliseconds 5
    }
    while ($clock.Elapsed.TotalSeconds -lt 6 -and -not $p.HasExited) { Start-Sleep -Milliseconds 100 }
    $p.Refresh()
    $mem = if ($p.HasExited) { $null } else { @($p.WorkingSet64, $p.PrivateMemorySize64) }
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(5000) | Out-Null }
    Start-Sleep 2
    if ($null -eq $first) { Write-Warning "run ${i}: no window in 30 s"; continue }
    $label = if ($i -eq 0) { 'warm-up (not counted)' } else { "run $i" }
    Write-Host ("{0}: first window {1:N2} s, idle working set {2} MB, private {3} MB" -f $label, $first, (Mb $mem[0]), (Mb $mem[1]))
    if ($i -gt 0) { $starts += $first; $ws += $mem[0]; $private += $mem[1] }
  }
  $results += [pscustomobject]@{
    App = $app.Name
    'Unpacked MB' = Mb $size.Total
    'DLLs' = "$($size.DllCount) / $(Mb $size.Dlls) MB"
    'Exe MB' = Mb $size.Exe
    'Zip MB' = $(if ($size.Zip) { Mb $size.Zip } else { '-' })
    'Installer MB' = $(if ($size.Installer) { Mb $size.Installer } else { '-' })
    'First window median s' = '{0:N2}' -f (Median $starts)
    'First window range s' = '{0:N2} - {1:N2}' -f ($starts | Measure-Object -Minimum).Minimum, ($starts | Measure-Object -Maximum).Maximum
    'Working set MB (median)' = Mb (Median $ws)
    'Private MB (median)' = Mb (Median $private)
  }
}
Write-Host ''
$results | Format-List
