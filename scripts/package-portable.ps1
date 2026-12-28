<#
 Assembles the PRIVATE portable build folder and ZIP from an already built release exe plus ./ghostscript.
 Output goes to ./portable/ (git-ignored). Do not publish: it bundles Ghostscript (AGPL) binaries and this
 project forbids public binary releases. Upload only as a workflow artifact of a PRIVATE repository.
#>
param(
  [string]$Exe = "target\release\cindrix-converter.exe",
  [string]$Commit = "",
  [string]$RunUrl = "",
  [string]$Version = "0.1.0"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exePath = Join-Path $root $Exe
if (-not (Test-Path $exePath)) { throw "Build first: cargo build --release -p cindrix-converter ($exePath missing)" }
if (-not (Test-Path (Join-Path $root "ghostscript\bin\gswin64c.exe"))) { throw "Run scripts\fetch-ghostscript.ps1 first" }
if (-not $Commit) { $Commit = (git -C $root rev-parse HEAD).Trim() }
$out = Join-Path $root "portable\CindrixConverter"
if (Test-Path (Join-Path $root "portable")) { Remove-Item -Recurse -Force (Join-Path $root "portable") }
New-Item -ItemType Directory -Path $out | Out-Null
Copy-Item $exePath (Join-Path $out "CindrixConverter.exe")
Copy-Item -Recurse (Join-Path $root "ghostscript") (Join-Path $out "ghostscript")
New-Item -ItemType Directory (Join-Path $out "licenses") | Out-Null
Copy-Item (Join-Path $root "ghostscript\doc\COPYING") (Join-Path $out "licenses\Ghostscript-AGPL-3.0.txt")
# redistributable ICC profiles + manifest + licence texts (Package C); registered automatically at first launch
Copy-Item -Recurse (Join-Path $root "resources\icc") (Join-Path $out "icc")
Copy-Item (Join-Path $root "docs\ICC-PROFILES.md") (Join-Path $out "licenses\ICC-PROFILES.md")
Copy-Item (Join-Path $root "THIRD-PARTY-NOTICES.md") (Join-Path $out "licenses\THIRD-PARTY-NOTICES.md")
# Cargo licence inventory (names/versions/licences of the Rust crates compiled into the exe)
if (Test-Path (Join-Path $root "portable-licenses.txt")) { Copy-Item (Join-Path $root "portable-licenses.txt") (Join-Path $out "licenses\Rust-and-npm-dependencies.txt") }
# optional independent PDF/A validator (veraPDF under MPL-2.0 + unmodified Temurin JRE), staged by fetch-validator.ps1
$valInfo = $null
if (Test-Path (Join-Path $root "validators\verapdf\verapdf.bat")) {
  Copy-Item -Recurse (Join-Path $root "validators") (Join-Path $out "validators")
  $vl = Join-Path $out "licenses\validators"; New-Item -ItemType Directory $vl | Out-Null
  Copy-Item (Join-Path $root "validators\licenses\*") $vl
  Copy-Item (Join-Path $root "docs\VALIDATORS.md") (Join-Path $out "licenses\VALIDATORS.md")
  $valInfo = Get-Content (Join-Path $root "validators\licenses\PROVENANCE.json") -Raw | ConvertFrom-Json
}
New-Item -ItemType Directory (Join-Path $out "CindrixData") | Out-Null
Set-Content (Join-Path $out "CindrixData\README.txt") "Cindrix Converter keeps its settings, history, reports and ICC library here (JSON files). Delete this folder's contents to reset the app. Nothing is sent anywhere."
$gsInfo = Get-Content (Join-Path $root "ghostscript\BUNDLE-INFO.json") -Raw | ConvertFrom-Json
@{
  app = "Cindrix Converter"; version = $Version; sourceCommit = $Commit; workflowRun = $RunUrl
  builtUtc = (Get-Date).ToUniversalTime().ToString("o")
  ghostscript = @{ version = $gsInfo.version; installer = $gsInfo.installer; installerSha256 = $gsInfo.sha256; source = $gsInfo.source }
  validators = $valInfo
  note = "Private personal-use build. Not for redistribution (contains Ghostscript, AGPL-3.0)."
} | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out "BUILD-INFO.json")
@"
CINDRIX CONVERTER - portable build for personal use (Windows 10/11, 64-bit)
=========================================================================
1. Extract the whole ZIP to a folder you can write to (for example C:\Tools\CindrixConverter or your Desktop).
   Do not run it from inside the ZIP, and keep the 'ghostscript' folder next to CindrixConverter.exe.
   If you extract under C:\Program Files the app cannot write its settings next to itself and will use
   %APPDATA%\CindrixConverter instead.
2. Double-click CindrixConverter.exe. Nothing needs to be installed: Ghostscript is bundled and found
   automatically. Settings, history and reports live in the CindrixData folder beside the exe.
3. Prerequisite: Microsoft Edge WebView2 Runtime (already present on current Windows 10/11 and any PC with
   Microsoft Edge). If the window stays blank or Windows reports a missing WebView2, install the
   "Evergreen Standalone Installer" from Microsoft once.
4. Windows SmartScreen may warn about an unsigned app: choose 'More info' > 'Run anyway' (this build is not code-signed).
5. First use: Settings > Engine should show Ghostscript $($gsInfo.version) (bundled). In ICC & Color import your printer's CMYK profile,
   then choose a printer profile on the Convert screen, add PDFs, choose an output folder and press Convert.
6. Results are never 'certified': PDF/X output is reported UNVERIFIED unless you validate it independently. PDF/A output is checked by the bundled veraPDF (validators folder; it validates PDF/A only, never PDF/X).
7. Source PDFs are never modified. To uninstall, delete the folder.

See BUILD-INFO.json for the exact source commit and licences\ for third-party notices (Ghostscript is AGPL-3.0).
"@ | Set-Content (Join-Path $out "README-START-HERE.txt")
$zip = Join-Path $root "portable\CindrixConverter-portable-win-x64.zip"
Compress-Archive -Path $out -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
Set-Content "$zip.sha256" "$hash  CindrixConverter-portable-win-x64.zip"
Write-Host "Private portable build: $out"
Write-Host "Zip: $zip"
Write-Host "SHA-256: $hash"
