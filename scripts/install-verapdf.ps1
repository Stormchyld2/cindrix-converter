<#
 CI-only: installs the veraPDF command-line validator (PDF/A) into a throw-away folder so the validator adapter can be tested
 against real positive/negative verdicts. veraPDF is never bundled with the app. Needs Java (present on GitHub runners).
 Prints the CLI path as the last line.
#>
param([string]$Dest = "C:\verapdf")
$ErrorActionPreference = "Stop"
$work = Join-Path $env:TEMP "verapdf-dl"; New-Item -ItemType Directory -Force $work | Out-Null
$zip = Join-Path $work "verapdf-installer.zip"
$urls = @("https://software.verapdf.org/releases/verapdf-installer.zip", "https://downloads.verapdf.org/rel/verapdf-installer.zip")
$ok = $false
foreach ($u in $urls) { try { Write-Host "Downloading $u"; Invoke-WebRequest -Uri $u -OutFile $zip -UseBasicParsing; $ok = $true; break } catch { Write-Host "failed: $($_.Exception.Message)" } }
if (-not $ok) { throw "veraPDF installer could not be downloaded from any known URL" }
Write-Output ("installer zip sha256: " + (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower())
Expand-Archive $zip -DestinationPath $work -Force
$jar = Get-ChildItem $work -Recurse -Filter "verapdf-izpack-installer-*.jar" | Select-Object -First 1
if (-not $jar) { throw "installer jar not found in the archive" }
$xml = @"
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<AutomatedInstallation langpack="eng">
  <com.izforge.izpack.panels.htmlhello.HTMLHelloPanel id="welcome"/>
  <com.izforge.izpack.panels.target.TargetPanel id="install_dir"><installpath>$Dest</installpath></com.izforge.izpack.panels.target.TargetPanel>
  <com.izforge.izpack.panels.packs.PacksPanel id="sdk_pack_select">
    <pack index="0" name="veraPDF Runnable Jar" selected="true"/>
    <pack index="1" name="veraPDF GUI" selected="true"/>
    <pack index="2" name="veraPDF Mac and *nix Scripts" selected="true"/>
    <pack index="3" name="veraPDF Validation model" selected="true"/>
    <pack index="4" name="veraPDF Documentation" selected="false"/>
    <pack index="5" name="veraPDF Sample Plugins" selected="false"/>
  </com.izforge.izpack.panels.packs.PacksPanel>
  <com.izforge.izpack.panels.install.InstallPanel id="install"/>
  <com.izforge.izpack.panels.finish.FinishPanel id="finish"/>
</AutomatedInstallation>
"@
Set-Content (Join-Path $work "auto-install.xml") $xml
java -jar $jar.FullName (Join-Path $work "auto-install.xml") 2>&1 | Write-Host
$cli = Join-Path $Dest "verapdf.bat"
if (-not (Test-Path $cli)) { Get-ChildItem $Dest -ErrorAction SilentlyContinue | Out-String | Write-Host; throw "verapdf.bat not found after install" }
& $cli --version
Write-Output $cli
