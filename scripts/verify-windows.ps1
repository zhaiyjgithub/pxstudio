<#
.SYNOPSIS
  Checks a Windows package of PXStudio (scripts\package-windows.ps1) the way a customer's PC would run it.

.DESCRIPTION
  - The package has PXStudio.exe, c_decoders\*_c.dll, resources\demo and resources\res.
  - Every DLL the executable, the plugins and the bundled DLLs import is in the package or in Windows.
  - A copy of the package in a new temporary folder, run with PATH set to Windows' folders only, passes
    the app's self-test (`--pxstudio-selftest`, src\shell\selftest.ts: the demo device captures, and the
    uart_c and i2c_c plugins decode), and every module it loads is the copy's or Windows'.
  The copy stays in %TEMP% (its path is printed) for a look afterwards.

.PARAMETER Package
  The package folder (default .nsh\out\PXStudio).
#>
[CmdletBinding()]
param([string]$Package)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Package) { $Package = Join-Path $repo '.nsh\out\PXStudio' }
$script:failed = 0
function Ok($text) { Write-Host "ok   $text" }
function Bad($text) { Write-Host "FAIL $text"; $script:failed++ }

# --- what the package holds --------------------------------------------------------------------
foreach ($part in 'PXStudio.exe', 'c_decoders', 'resources\demo', 'resources\res', 'nsh\bundle.nshc') {
  if (Test-Path (Join-Path $Package $part)) { Ok "has $part" } else { Bad "no $part in $Package" }
}
$plugins = @(Get-ChildItem (Join-Path $Package 'c_decoders') -Filter '*_c.dll' -ErrorAction SilentlyContinue)
if ($plugins.Count -gt 100) { Ok "$($plugins.Count) decoder plugins" } else { Bad "only $($plugins.Count) decoder plugins" }

# --- every import resolves inside the package or Windows ------------------------------------------
$readobj = @((Get-Command llvm-readobj.exe -ErrorAction SilentlyContinue).Source, "$env:ProgramFiles\LLVM\bin\llvm-readobj.exe") |
  Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($readobj) {
  $inPackage = @{}
  Get-ChildItem $Package -File -Filter *.dll | ForEach-Object { $inPackage[$_.Name.ToLower()] = $true }
  $system = Join-Path $env:SystemRoot 'System32'
  $missing = @{}
  $binaries = @(Get-Item (Join-Path $Package 'PXStudio.exe')) + @(Get-ChildItem $Package -File -Filter *.dll) + $plugins
  foreach ($bin in $binaries) {
    foreach ($line in & $readobj --coff-imports $bin.FullName) {
      if ($line -notmatch '^\s*Name:\s*(\S+\.dll)\s*$') { continue }
      $name = $Matches[1].ToLower()
      # api-ms-* and ext-ms-* are API sets the loader maps onto Windows' own DLLs.
      if ($inPackage[$name] -or $name -match '^(api|ext)-ms-' -or (Test-Path (Join-Path $system $name))) { continue }
      $missing["$name (by $($bin.Name))"] = $true
    }
  }
  if ($missing.Count) { Bad "imports found neither in the package nor in Windows: $(($missing.Keys | Sort-Object) -join '; ')" }
  else { Ok "every import of $($binaries.Count) binaries is in the package or in Windows" }
} else {
  Write-Warning 'llvm-readobj not found (it comes with LLVM): import check skipped'
}

# --- the self-test, from a copy ---------------------------------------------------------------
$work = Join-Path $env:TEMP ("pxstudio-verify-" + [DateTime]::Now.ToString('yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $work | Out-Null
Copy-Item $Package -Destination $work -Recurse
$copy = Join-Path $work (Split-Path $Package -Leaf)
$exe = Join-Path $copy 'PXStudio.exe'

# nsh.json `singleInstance`: a running PXStudio would take the launch over and the self-test never run.
if (Get-Process PXStudio -ErrorAction SilentlyContinue) { throw 'PXStudio is running: quit it first' }
# The app's log (a packaged app's, in its data folder): the self-test line goes there.
$appId = (Get-Content (Join-Path $Package 'nsh\app.json') -Raw | ConvertFrom-Json).id
$appLog = Join-Path $env:APPDATA "$appId\logs\app.log"
$logStart = if (Test-Path $appLog) { (Get-Item $appLog).Length } else { 0 }

$psi = New-Object System.Diagnostics.ProcessStartInfo -ArgumentList $exe, '--pxstudio-selftest'
$psi.UseShellExecute = $false
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$psi.WorkingDirectory = $work
# Nothing from the development machine on PATH: only Windows' own folders.
$psi.EnvironmentVariables['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\Wbem"
$process = [System.Diagnostics.Process]::Start($psi)
$stdout = $process.StandardOutput.ReadToEndAsync()
$stderr = $process.StandardError.ReadToEndAsync()
$modules = @{}
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not $process.HasExited -and $clock.Elapsed.TotalSeconds -lt 180) {
  try { $process.Refresh(); foreach ($m in $process.Modules) { $modules[$m.FileName] = $true } } catch { }
  Start-Sleep -Milliseconds 250
}
if (-not $process.HasExited) { $process.Kill(); Bad 'the self-test did not finish in 180 s' }
# What this run added to the app's log, then the core's own output.
$added = ''
if (Test-Path $appLog) {
  $stream = [IO.File]::Open($appLog, 'Open', 'Read', 'ReadWrite')
  try {
    # A rolled-over log starts again from the beginning.
    if ($stream.Length -ge $logStart) { $stream.Position = $logStart }
    $added = (New-Object IO.StreamReader($stream)).ReadToEnd()
  } finally { $stream.Dispose() }
}
$log = $added + "`n" + $stdout.Result + "`n" + $stderr.Result
Set-Content (Join-Path $work 'selftest.log') $log

$line = ($log -split "`r?`n" | Where-Object { $_ -match 'PXSTUDIO-SELFTEST ' } | Select-Object -Last 1)
if (-not $line) { Bad "no PXSTUDIO-SELFTEST line (see $work\selftest.log)" }
else {
  $json = $line.Substring($line.IndexOf('PXSTUDIO-SELFTEST ') + 'PXSTUDIO-SELFTEST '.Length)
  if ($json -match '"ok":\s*true') { Ok "self-test: $json" } else { Bad "self-test: $json" }
}

$outside = $modules.Keys | Where-Object { -not $_.StartsWith($copy, [StringComparison]::OrdinalIgnoreCase) -and -not $_.StartsWith($env:SystemRoot, [StringComparison]::OrdinalIgnoreCase) }
if ($outside) { Bad "loaded from outside the copy and Windows: $(($outside | Sort-Object) -join '; ')" }
elseif ($modules.Count) { Ok "all $($modules.Count) loaded modules are the copy's or Windows'" }
if ($modules.ContainsKey((Join-Path $copy 'glib-2.0-0.dll'))) { Ok 'loaded glib-2.0-0.dll from the copy' } else { Bad 'glib-2.0-0.dll was not loaded from the copy' }
# Plugins load and unload quickly, between two looks at the module list: one from the copy is enough,
# with the check above that none came from anywhere else.
$seen = @($modules.Keys | Where-Object { $_.StartsWith((Join-Path $copy 'c_decoders\'), [StringComparison]::OrdinalIgnoreCase) })
if ($seen) { Ok "loaded decoder plugins from the copy: $(($seen | ForEach-Object { Split-Path $_ -Leaf } | Sort-Object) -join ', ')" }
else { Bad 'no decoder plugin was seen loading from the copy' }

Write-Host "copy and log: $work"
if ($script:failed) { Write-Host "$($script:failed) check(s) failed"; exit 1 }
Write-Host 'all checks passed'
