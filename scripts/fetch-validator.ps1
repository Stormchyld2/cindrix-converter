<#
 Build-time input for the PRIVATE portable build: stages ./validators/ with
   validators/verapdf/   veraPDF 1.30.x command line (CLI only: bin/cli-*.jar, config, plugins, verapdf.bat)
   validators/jre/       Eclipse Temurin 21 JRE (unmodified)
   validators/licenses/  licence and notice files, plus PROVENANCE.json (versions, download URLs, SHA-256)
 Nothing is downloaded by the application itself. The folder is git-ignored. veraPDF is used under the
 Mozilla Public License 2.0 (one of its two licence options), unmodified; Temurin is GPL-2.0 with the Classpath Exception.
#>
param([string]$Out = "validators")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$dest = Join-Path $root $Out
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory $dest | Out-Null
$stage = "C:\verapdf-stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
$lines = ./scripts/install-verapdf.ps1 -Dest $stage
$lines | Select-Object -SkipLast 1 | Write-Host
$zipSha = ($lines | Where-Object { $_ -match "^installer zip sha256: " } | Select-Object -First 1) -replace "^installer zip sha256: ", ""
$vp = Join-Path $dest "verapdf"
New-Item -ItemType Directory $vp | Out-Null
$cli = Get-ChildItem (Join-Path $stage "bin") -Filter "cli-*.jar" | Select-Object -First 1
if (-not $cli) { throw "veraPDF cli jar not found" }
New-Item -ItemType Directory (Join-Path $vp "bin") | Out-Null
Copy-Item $cli.FullName (Join-Path $vp "bin")
Copy-Item -Recurse (Join-Path $stage "config") (Join-Path $vp "config")
Copy-Item -Recurse (Join-Path $stage "plugins") (Join-Path $vp "plugins")
Copy-Item (Join-Path $stage "verapdf.bat") $vp
$ver = (& (Join-Path $vp "verapdf.bat") --version 2>&1 | Select-Object -First 1) -join ""
Write-Host "staged: $ver"

# licences: veraPDF MPL text + the notices that ship inside the jar (third-party components it contains)
$lic = Join-Path $dest "licenses"; New-Item -ItemType Directory $lic | Out-Null
Copy-Item (Join-Path $root "resources\licenses\verapdf\LICENSE.MPL") (Join-Path $lic "veraPDF-LICENSE-MPL-2.0.txt")
Add-Type -AssemblyName System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::OpenRead($cli.FullName)
foreach ($e in $z.Entries | Where-Object { $_.FullName -match "^META-INF/([A-Za-z-]*(LICENSE|NOTICE)[A-Za-z.-]*|[A-Za-z]+-(ThirdParty-)?LICENSE)$" -and $_.Length -gt 0 }) {
  $name = "veraPDF-jar-" + ($e.FullName -replace "^META-INF/", "")
  $sr = New-Object IO.StreamReader($e.Open()); $t = $sr.ReadToEnd(); $sr.Close()
  Set-Content (Join-Path $lic $name) $t
}
$z.Dispose()

# Temurin JRE (unmodified), checksum from the Adoptium API and verified after download
$meta = Invoke-RestMethod "https://api.adoptium.net/v3/assets/latest/21/hotspot?architecture=x64&image_type=jre&os=windows&vendor=eclipse"
$b = $meta[0].binary.package
$jz = Join-Path $env:TEMP "temurin-jre.zip"
Invoke-WebRequest $b.link -OutFile $jz -UseBasicParsing
$jsha = (Get-FileHash $jz -Algorithm SHA256).Hash.ToLower()
if ($jsha -ne $b.checksum.ToLower()) { throw "JRE checksum mismatch: $jsha vs $($b.checksum)" }
$jx = Join-Path $env:TEMP "temurin-x"; if (Test-Path $jx) { Remove-Item -Recurse -Force $jx }
Expand-Archive $jz $jx -Force
$jroot = (Get-ChildItem $jx | Select-Object -First 1).FullName
Copy-Item -Recurse $jroot (Join-Path $dest "jre")
Copy-Item (Join-Path $jroot "NOTICE") (Join-Path $lic "Temurin-NOTICE.txt") -ErrorAction SilentlyContinue
$rel = Get-Content (Join-Path $jroot "release") -Raw
$srcRepo = ([regex]::Match($rel, 'SOURCE_REPO="([^"]+)"')).Groups[1].Value
$srcRef = ([regex]::Match($rel, 'SOURCE="([^"]+)"')).Groups[1].Value
$jv = & (Join-Path $dest "jre\bin\java.exe") -version 2>&1 | Select-Object -First 1
@{
  verapdf = @{ version = $ver; installerZipSha256 = $zipSha; installerUrl = "https://software.verapdf.org/releases/verapdf-installer.zip"; licenceChosen = "MPL-2.0 (veraPDF is offered under GPLv3+ or MPLv2+)"; source = "https://github.com/veraPDF (veraPDF-apps and veraPDF-library, tag v1.30.4)"; modified = $false; componentsShipped = "CLI jar, config, plugins folder, verapdf.bat; the GUI and uninstaller are not shipped" }
  jre = @{ release = $meta[0].release_name; file = $b.name; sha256 = $jsha; url = $b.link; licence = "GPL-2.0-only WITH Classpath-exception-2.0 (OpenJDK); see jre/legal/*"; sourceRepo = $srcRepo; sourceRef = $srcRef; modified = $false; version = "$jv" }
} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $lic "PROVENANCE.json")
Write-Host "validators staged in $dest"
