<#
 Assembles a PRIVATE portable build folder (and zip) from an already built release exe plus ./ghostscript.
 The output goes to ./portable/ which is git-ignored. Do not publish it: the bundle contains Ghostscript
 (AGPL) binaries and this project forbids public binary releases.
#>
param([string]$Exe = "target\release\cindrix-converter.exe")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exePath = Join-Path $root $Exe
if (-not (Test-Path $exePath)) { throw "Build first: cargo build --release -p cindrix-converter ($exePath missing)" }
if (-not (Test-Path (Join-Path $root "ghostscript\bin\gswin64c.exe"))) { throw "Run scripts\fetch-ghostscript.ps1 first" }
$out = Join-Path $root "portable\CindrixConverter"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Path $out | Out-Null
Copy-Item $exePath (Join-Path $out "CindrixConverter.exe")
Copy-Item -Recurse (Join-Path $root "ghostscript") (Join-Path $out "ghostscript")
New-Item -ItemType Directory (Join-Path $out "licenses") | Out-Null
Copy-Item (Join-Path $root "ghostscript\doc\COPYING") (Join-Path $out "licenses\Ghostscript-AGPL-3.0.txt")
Copy-Item (Join-Path $root "THIRD-PARTY-NOTICES.md") (Join-Path $out "licenses\THIRD-PARTY-NOTICES.md")
New-Item -ItemType Directory (Join-Path $out "CindrixData") | Out-Null   # portable settings/history/reports live here
$zip = Join-Path $root "portable\CindrixConverter-portable.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $out -DestinationPath $zip
Write-Host "Private portable build: $out`nZip: $zip (do not publish)"
