<#
.SYNOPSIS
  Packages PXStudio for Windows: .nsh\out\PXStudio\, PXStudio.zip and PXStudio-setup.exe.

.DESCRIPTION
  1. `nsh package App.tsx --target windows` (the app, the zip, the Inno Setup script and installer).
  2. Copies the C decoder plugins (`*_c.dll`) from the release build of the core into `c_decoders\`.
  3. Copies core\resources\{demo,res} (demo data, firmware) into `resources\`.
  4. Copies every DLL the executable and the plugins load from vcpkg, and theirs, next to the executable.
  5. Compiles the installer and the zip again, with all of it.
  src\..\paths.rs finds `c_decoders\` and `resources\` next to the executable (docs/packaging.md).
  The executable and the installer are not signed.

.PARAMETER SkipPackage
  Reuses .nsh\out\PXStudio from the last `nsh package` instead of building again.

.EXAMPLE
  scripts\package-windows.ps1
  scripts\verify-windows.ps1
#>
[CmdletBinding()]
param([switch]$SkipPackage)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$out = Join-Path $repo '.nsh\out'
$pkg = Join-Path $out 'PXStudio'
function Step($text) { Write-Host "==> $text" }

# --- 1. nsh package --------------------------------------------------------------------------
if (-not $SkipPackage) {
  Step 'nsh package App.tsx --target windows'
  Push-Location $repo
  try { & nsh package App.tsx --target windows; if ($LASTEXITCODE) { throw "nsh package failed ($LASTEXITCODE)" } }
  finally { Pop-Location }
}
if (-not (Test-Path (Join-Path $pkg 'PXStudio.exe'))) { throw "no $pkg\PXStudio.exe: run without -SkipPackage" }

# --- 2. the C decoder plugins ----------------------------------------------------------------
# The release runner's build of the core (build.rs: <target>\runner\build\pxstudio-core\<hash>\out\build\lib).
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' }
$decoders = if ($env:PXSTUDIO_DECODER_DIR) { Get-Item $env:PXSTUDIO_DECODER_DIR } else {
  Get-ChildItem (Join-Path $target 'runner\build') -Recurse -Directory -Filter c_decoders -ErrorAction SilentlyContinue |
    Where-Object { $_.Parent.Name -eq 'lib' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
}
if (-not $decoders) { throw "no c_decoders under $target\runner\build: set PXSTUDIO_DECODER_DIR" }
$plugins = Get-ChildItem $decoders.FullName -Filter '*_c.dll'
Step "$($plugins.Count) decoder plugins from $($decoders.FullName)"
$pluginDir = New-Item -ItemType Directory -Force (Join-Path $pkg 'c_decoders')
$plugins | Copy-Item -Destination $pluginDir -Force

# --- 3. resources ----------------------------------------------------------------------------
Step 'core\resources\{demo,res} -> resources\'
$resources = New-Item -ItemType Directory -Force (Join-Path $pkg 'resources')
foreach ($sub in 'demo', 'res') { Copy-Item (Join-Path $repo "core\resources\$sub") -Destination $resources -Recurse -Force }

# --- 4. vcpkg's DLLs, as the executable and the plugins load them --------------------------------
$triplet = if ($env:VCPKG_TARGET_TRIPLET) { $env:VCPKG_TARGET_TRIPLET } else { 'x64-windows' }
$installed = @($env:VCPKG_INSTALLED_DIR, (Join-Path $repo 'vcpkg_installed'), $(if ($env:VCPKG_ROOT) { Join-Path $env:VCPKG_ROOT 'installed' })) |
  Where-Object { $_ -and (Test-Path (Join-Path $_ "$triplet\bin\glib-2.0-0.dll")) } | Select-Object -First 1
if (-not $installed) { throw "vcpkg's $triplet DLLs not found: run ``vcpkg install --triplet $triplet`` in the repository" }
$vcpkgBin = Join-Path $installed "$triplet\bin"
$readobj = @((Get-Command llvm-readobj.exe -ErrorAction SilentlyContinue).Source, "$env:ProgramFiles\LLVM\bin\llvm-readobj.exe") |
  Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $readobj) { throw 'llvm-readobj not found (it comes with LLVM)' }
function Imports($file) { & $readobj --coff-imports $file | ForEach-Object { if ($_ -match '^\s*Name:\s*(\S+\.dll)\s*$') { $Matches[1] } } }

$queue = [Collections.Generic.Queue[string]]::new()
@((Join-Path $pkg 'PXStudio.exe')) + $plugins.FullName | ForEach-Object { $queue.Enqueue($_) }
$bundled = @{}
while ($queue.Count) {
  foreach ($name in Imports $queue.Dequeue()) {
    $from = Join-Path $vcpkgBin $name
    if (-not $bundled.ContainsKey($name.ToLower()) -and (Test-Path $from)) {
      $bundled[$name.ToLower()] = $true
      Copy-Item $from -Destination $pkg -Force
      $queue.Enqueue($from)
    }
  }
}
Step "$($bundled.Count) DLLs from $vcpkgBin`: $(($bundled.Keys | Sort-Object) -join ', ')"

# --- 5. the installer and the zip, again ---------------------------------------------------------
$iss = Join-Path $out 'PXStudio.iss'
$script = Get-Content $iss -Raw
# An upgrade drops the plugins and resources of the version it replaces, as it does nsh\.
if ($script -notmatch [regex]::Escape('{app}\c_decoders')) {
  $script = $script -replace '(\[InstallDelete\]\r?\n)', "`$1Type: filesandordirs; Name: `"{app}\c_decoders`"`r`nType: filesandordirs; Name: `"{app}\resources`"`r`n"
  Set-Content $iss $script -NoNewline -Encoding UTF8
}
$iscc = @((Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source, "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
  Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($iscc) {
  Step 'Inno Setup -> PXStudio-setup.exe'
  # /O: next to the script, where nsh puts it (ISCC's own default is an Output\ subfolder).
  & $iscc /Q "/O$out" $iss; if ($LASTEXITCODE) { throw "ISCC failed ($LASTEXITCODE)" }
} else {
  Write-Warning 'Inno Setup 6 is not installed (winget install JRSoftware.InnoSetup): no installer'
}
Step 'PXStudio.zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = Join-Path $out 'PXStudio.zip'
if (Test-Path $zip) { Remove-Item $zip }
[IO.Compression.ZipFile]::CreateFromDirectory($pkg, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)

$size = (Get-ChildItem $pkg -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("Done: {0} ({1:N0} MB), {2}, {3}" -f $pkg, $size, $zip, (Join-Path $out 'PXStudio-setup.exe'))
