<#
 Downloads the pinned official 64-bit Ghostscript installer from Artifex's GitHub release,
 verifies its SHA-256, and extracts it WITHOUT installing (no registry, no PATH) into
 <repo>/ghostscript/ (git-ignored: bundled binaries must never be committed or published).
 Requires 7-Zip (7z.exe) on PATH or in Program Files.
#>
param(
  [string]$Dest = (Join-Path (Split-Path $PSScriptRoot -Parent) "ghostscript"),
  [switch]$SkipVcRuntime
)
$ErrorActionPreference = "Stop"
$Version = "10.08.1"
$Tag     = "gs10081"
$File    = "gs10081w64.exe"
$Sha256  = "e661bfbbbbbd3935a5b6f26dd5e5856e3b1434288178a1132be1cdd5fc28adb8"
$Url     = "https://github.com/ArtifexSoftware/ghostpdl-downloads/releases/download/$Tag/$File"

$work = Join-Path ([IO.Path]::GetTempPath()) ("cindrix-gs-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $work | Out-Null
try {
  $installer = Join-Path $work $File
  Write-Host "Downloading $Url"
  Invoke-WebRequest -Uri $Url -OutFile $installer -UseBasicParsing
  $actual = (Get-FileHash -Algorithm SHA256 -Path $installer).Hash.ToLowerInvariant()
  if ($actual -ne $Sha256) { throw "SHA-256 mismatch for $File`: expected $Sha256, got $actual" }
  Write-Host "SHA-256 verified."

  $sevenZip = (Get-Command 7z.exe -ErrorAction SilentlyContinue).Source
  if (-not $sevenZip) { foreach ($p in @("$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe")) { if (Test-Path $p) { $sevenZip = $p; break } } }
  if (-not $sevenZip) { throw "7z.exe not found. Install 7-Zip (it is only used to unpack the installer; Ghostscript itself is not installed)." }

  $x = Join-Path $work "x"
  & $sevenZip x -y "-o$x" $installer | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "7z extraction failed ($LASTEXITCODE)" }

  if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
  New-Item -ItemType Directory -Path $Dest | Out-Null
  foreach ($d in "bin", "lib", "Resource", "iccprofiles", "doc") {
    $src = Join-Path $x $d
    if (-not (Test-Path $src)) { throw "Expected folder '$d' missing from the installer payload" }
    Copy-Item -Recurse $src (Join-Path $Dest $d)
  }
  # Only the console exe and the DLL are needed by the app.
  foreach ($f in "gswin64c.exe", "gsdll64.dll") { if (-not (Test-Path (Join-Path $Dest "bin\$f"))) { throw "bin\$f missing" } }
  if (-not (Test-Path (Join-Path $Dest "doc\COPYING"))) { throw "doc\COPYING (AGPL licence text) missing" }

  # The Ghostscript DLLs need the Microsoft Visual C++ x64 runtime. Copy the app-local redistributable DLLs
  # if present on this machine (best effort); otherwise the target machine needs the VC++ 2015-2022 x64 redistributable.
  if (-not $SkipVcRuntime) {
    foreach ($f in "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll") {
      $sys = Join-Path $env:SystemRoot "System32\$f"
      if (Test-Path $sys) { Copy-Item $sys (Join-Path $Dest "bin\$f") } else { Write-Warning "$f not found in System32; not bundled" }
    }
  }
  @{ version = $Version; installer = $File; sha256 = $Sha256; source = $Url } | ConvertTo-Json | Set-Content (Join-Path $Dest "BUNDLE-INFO.json")
  Write-Host "Ghostscript $Version extracted to $Dest"
  & (Join-Path $Dest "bin\gswin64c.exe") --version
} finally {
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
