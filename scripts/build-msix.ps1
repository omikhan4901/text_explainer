# Builds the Microsoft Store package (MSIX) of Plainly from a `tauri build --no-bundle`
# (docs/STORE_PLAN.md). Stages the app in the same layout the NSIS installer makes (the app
# finds its engine and dictionary through resource_dir(), the exe's folder), makes the logo
# assets, fills in the manifest, then runs makepri and makeappx from the Windows SDK.
# The package is unsigned: the Store signs it. scripts/smoke-msix.ps1 test-signs a copy.
#   ./scripts/build-msix.ps1 -Version 0.1.42
param(
  [Parameter(Mandatory)][string]$Version,
  [string]$IdentityName = "Plainly.Test",
  [string]$Publisher = "CN=PlainlyTest",
  [string]$PublisherDisplayName = "Plainly",
  [string]$Out = "target/msix"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

# The Store needs four parts with a last part of 0.
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 0.1.42, not '$Version'" }
$packageVersion = "$Version.0"

# Newest SDK version folder first, then the unversioned bin\x64.
function Find-SdkTool($name) {
  $bin = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
  $versioned = Get-ChildItem $bin -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName "x64\$name" }
  foreach ($candidate in @($versioned) + (Join-Path $bin "x64\$name")) {
    if (Test-Path $candidate) { return $candidate }
  }
  throw "$name isn't installed (looked in $bin): install the Windows 10/11 SDK"
}

function Invoke-Tool($exe, [string[]]$arguments) {
  & $exe @arguments
  if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $exe -Leaf) failed with $LASTEXITCODE" }
}

$exe = Join-Path $root "target/release/Plainly.exe"
$resources = Join-Path $root "src-tauri/resources"
foreach ($f in $exe, (Join-Path $resources "llama/llama-server.exe"), (Join-Path $resources "dictionary.sqlite")) {
  if (-not (Test-Path $f)) { throw "Missing $f (run tauri build --no-bundle, fetch-llama.py and build-dictionary.py first)" }
}
$makeappx = Find-SdkTool "makeappx.exe"
$makepri = Find-SdkTool "makepri.exe"

$out = if ([IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path $root $Out }
$staging = Join-Path $out "staging"
if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $staging "resources/llama"), (Join-Path $staging "Assets") | Out-Null

# The same files as tauri.conf.json > bundle > resources.
Copy-Item $exe $staging
Copy-Item (Join-Path $resources "llama/*") (Join-Path $staging "resources/llama") -Recurse
Copy-Item (Join-Path $resources "dictionary.sqlite") (Join-Path $staging "resources")
$license = Join-Path $resources "WORDNET-LICENSE.txt"
if (Test-Path $license) { Copy-Item $license (Join-Path $staging "resources") }

# Logo assets from the 512 px app icon, on a transparent background.
Add-Type -AssemblyName System.Drawing
$icon = [System.Drawing.Image]::FromFile((Join-Path $root "src-tauri/icons/icon.png"))
try {
  $sizes = @(
    @{ Name = "Square44x44Logo.png"; W = 44; H = 44 },
    @{ Name = "Square150x150Logo.png"; W = 150; H = 150 },
    @{ Name = "StoreLogo.png"; W = 50; H = 50 },
    @{ Name = "Wide310x150Logo.png"; W = 310; H = 150 }
  )
  foreach ($s in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap $s.W, $s.H
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
      $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
      $g.Clear([System.Drawing.Color]::Transparent)
      $side = [Math]::Min($s.W, $s.H)
      $g.DrawImage($icon, [int](($s.W - $side) / 2), [int](($s.H - $side) / 2), $side, $side)
      $bmp.Save((Join-Path $staging "Assets/$($s.Name)"), [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
      $g.Dispose()
      $bmp.Dispose()
    }
  }
} finally {
  $icon.Dispose()
}

# XML-escape the values: a publisher such as "CN=A & B" would otherwise break the manifest.
$esc = { param($v) [System.Security.SecurityElement]::Escape($v) }
$manifest = Get-Content (Join-Path $root "src-tauri/windows/msix/AppxManifest.xml") -Raw
$manifest = $manifest.Replace("{{IDENTITY_NAME}}", (& $esc $IdentityName))
$manifest = $manifest.Replace("{{PUBLISHER_DISPLAY_NAME}}", (& $esc $PublisherDisplayName))
$manifest = $manifest.Replace("{{PUBLISHER}}", (& $esc $Publisher))
$manifest = $manifest.Replace("{{VERSION}}", $packageVersion)
if ($manifest -match '\{\{[A-Z_]+\}\}') { throw "Manifest placeholder $($Matches[0]) wasn't filled" }
[IO.File]::WriteAllText((Join-Path $staging "AppxManifest.xml"), $manifest, (New-Object System.Text.UTF8Encoding $false))

$priConfig = Join-Path $out "priconfig.xml"
Invoke-Tool $makepri @("createconfig", "/cf", $priConfig, "/dq", "en-US", "/o")
Invoke-Tool $makepri @("new", "/pr", $staging, "/cf", $priConfig, "/mn", (Join-Path $staging "AppxManifest.xml"), "/of", (Join-Path $staging "resources.pri"), "/o")

$package = Join-Path $out "Plainly-$Version-x64.msix"
Invoke-Tool $makeappx @("pack", "/d", $staging, "/p", $package, "/o")

$mb = (Get-Item $package).Length / 1MB
Write-Host ("Built {0} ({1:N1} MB), version {2}, identity {3}" -f $package, $mb, $packageVersion, $IdentityName)
