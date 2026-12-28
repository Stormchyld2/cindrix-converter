<#
 Verifies a portable ZIP: integrity (every entry readable), expected contents, bundled engine runs from the
 extracted location with a scrubbed environment, and the DLL dependencies of the shipped executables.
 Writes a human-readable report to stdout. Exits non-zero on any failed check.
#>
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$ExtractTo)
$ErrorActionPreference = "Stop"
$fail = @()
function Check($name, $ok, $detail = "") { $s = if ($ok) { "PASS" } else { "FAIL" }; Write-Host ("[{0}] {1} {2}" -f $s, $name, $detail); if (-not $ok) { $script:fail += $name } }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::OpenRead($Zip)
$names = $z.Entries | ForEach-Object { $_.FullName }
$bytes = 0; $bad = 0
foreach ($e in $z.Entries) { if ($e.Length -gt 0) { try { $s = $e.Open(); $buf = New-Object byte[] 65536; while (($n = $s.Read($buf, 0, $buf.Length)) -gt 0) { $bytes += $n }; $s.Dispose() } catch { $bad++ } } }
$z.Dispose()
Check "zip entries all readable (CRC verified while inflating)" ($bad -eq 0) "$($names.Count) entries, $bytes bytes inflated"
$need = @("CindrixConverter/CindrixConverter.exe", "CindrixConverter/ghostscript/bin/gswin64c.exe", "CindrixConverter/ghostscript/bin/gsdll64.dll",
  "CindrixConverter/ghostscript/lib/", "CindrixConverter/ghostscript/Resource/", "CindrixConverter/ghostscript/iccprofiles/", "CindrixConverter/ghostscript/doc/COPYING",
  "CindrixConverter/licenses/Ghostscript-AGPL-3.0.txt", "CindrixConverter/licenses/THIRD-PARTY-NOTICES.md", "CindrixConverter/licenses/ICC-PROFILES.md", "CindrixConverter/icc/MANIFEST.json", "CindrixConverter/icc/GRACoL2006_Coated1v2.icc", "CindrixConverter/icc/SWOP2006_Coated3v2.icc", "CindrixConverter/icc/ISOcoated_v2_eci.icc", "CindrixConverter/icc/CindrixGrayGamma22.icc", "CindrixConverter/icc/sRGB2014.icc", "CindrixConverter/icc/eciRGB_v2.icc", "CindrixConverter/icc/licenses/IDEAlliance.txt", "CindrixConverter/icc/licenses/ECI-Heidelberg.txt", "CindrixConverter/README-START-HERE.txt", "CindrixConverter/BUILD-INFO.json", "CindrixConverter/CindrixData/README.txt")
$need += @("CindrixConverter/validators/verapdf/verapdf.bat", "CindrixConverter/validators/verapdf/bin/", "CindrixConverter/validators/jre/bin/java.exe", "CindrixConverter/validators/jre/legal/", "CindrixConverter/validators/licenses/PROVENANCE.json", "CindrixConverter/validators/licenses/veraPDF-LICENSE-MPL-2.0.txt", "CindrixConverter/licenses/validators/PROVENANCE.json", "CindrixConverter/licenses/validators/veraPDF-LICENSE-MPL-2.0.txt", "CindrixConverter/licenses/VALIDATORS.md")
foreach ($n in $need) { Check "contains $n" ([bool]($names | Where-Object { $_ -eq $n -or ($n.EndsWith("/") -and $_.StartsWith($n)) } | Select-Object -First 1)) }
Check "no source/dev files shipped" (-not ($names | Where-Object { $_ -match "\.(rs|ts|svelte|pdb)$|node_modules|/target/|\.env" } | Select-Object -First 1))

if (Test-Path $ExtractTo) { Remove-Item -Recurse -Force $ExtractTo }
Expand-Archive -Path $Zip -DestinationPath $ExtractTo
$app = Join-Path $ExtractTo "CindrixConverter"
$exe = Join-Path $app "CindrixConverter.exe"
$gs = Join-Path $app "ghostscript\bin\gswin64c.exe"
$info = Get-Content (Join-Path $app "BUILD-INFO.json") -Raw | ConvertFrom-Json
Check "BUILD-INFO names a 40-char source commit" ($info.sourceCommit -match "^[0-9a-f]{40}$") $info.sourceCommit
$ver = & $gs --version
Check "bundled Ghostscript runs from the extracted folder" ($LASTEXITCODE -eq 0 -and $ver -eq $info.ghostscript.version) "version $ver"
# the bundled validator must run with ONLY the bundled runtime (no Java from the system)
$jre = Join-Path $app "validators\jre"
$sysPath = ($env:PATH -split ";" | Where-Object { $_ -and $_ -notmatch "(?i)java|jdk|jre|temurin|hostedtoolcache" }) -join ";"
$savedPath = $env:PATH; $savedJH = $env:JAVA_HOME
$env:JAVA_HOME = $null; $env:PATH = $sysPath
Check "no system java is visible for the validator test" ($null -eq (Get-Command java -ErrorAction SilentlyContinue))
$env:PATH = "$jre\bin;$sysPath"
$vv = & (Join-Path $app "validators\verapdf\verapdf.bat") --version 2>&1 | Select-Object -First 1
Check "bundled veraPDF runs from the extracted folder with the bundled Java only" ($LASTEXITCODE -eq 0 -and "$vv" -match "veraPDF") "$vv"
$jv = & (Join-Path $jre "bin\java.exe") -version 2>&1 | Select-Object -First 1
Check "bundled Java is Temurin" ("$jv" -match "openjdk") "$jv"
$env:PATH = $savedPath; $env:JAVA_HOME = $savedJH
$sig = (Get-AuthenticodeSignature $exe).Status
Write-Host "Authenticode status of the exe: $sig (unsigned is expected)"
Write-Host ("exe size: {0:N0} bytes; sha256 {1}" -f (Get-Item $exe).Length, (Get-FileHash -Algorithm SHA256 $exe).Hash.ToLower())

# DLL dependencies: which non-OS DLLs do the shipped binaries import, and are they shipped?
$dumpbin = Get-ChildItem "${env:ProgramFiles}\Microsoft Visual Studio","${env:ProgramFiles(x86)}\Microsoft Visual Studio" -Recurse -Filter dumpbin.exe -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match "Hostx64\\x64" } | Select-Object -First 1
if ($dumpbin) {
  $env:PATH = "$($dumpbin.DirectoryName);$env:PATH"
  foreach ($f in @($exe, $gs, (Join-Path $app "ghostscript\bin\gsdll64.dll"))) {
    $deps = & $dumpbin.FullName /dependents $f 2>&1 | Where-Object { $_ -match "^\s+\S+\.dll\s*$" } | ForEach-Object { $_.Trim() }
    Write-Host "`n$([IO.Path]::GetFileName($f)) imports: $($deps -join ', ')"
    foreach ($d in $deps) {
      $local = Test-Path (Join-Path (Split-Path $f) $d)
      $isCrt = $d -match "^(vcruntime|msvcp|concrt|vcomp)\d*" 
      if ($isCrt) { Check "VC++ runtime DLL $d shipped next to $([IO.Path]::GetFileName($f))" $local }
    }
  }
} else { Write-Host "dumpbin not found; dependency listing skipped" }
if ($fail.Count) { throw "Package verification failed: $($fail -join '; ')" }
Write-Host "`nPackage verification passed."
