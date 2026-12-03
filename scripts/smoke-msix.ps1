# Smoke-tests the Store package (docs/STORE_PLAN.md, step 1): signs a copy with a throwaway
# self-signed certificate, installs it, starts Plainly through its package identity (the way
# the Start menu does), and waits for the "Plainly started" log line with the engine and
# dictionary found. Reports where the app's log and settings land inside a package, which
# the plan needs to know. Runs as admin on the Windows CI job after build-msix.ps1; the
# package it was given stays unsigned. Cleans up the package and the certificate.
# -KeepSignedCopy <folder> also keeps the test-signed package and the certificate's public
# half there, for installing on a real PC (scripts/install-test-msix.ps1,
# docs/testing/store.md). The private key never leaves this machine and is deleted.
#   ./scripts/smoke-msix.ps1 -Package target/msix/Plainly-0.1.42-x64.msix
param(
  [Parameter(Mandatory)][string]$Package,
  [string]$IdentityName = "Plainly.Test",
  [string]$Publisher = "CN=PlainlyTest",
  [string]$KeepSignedCopy
)
$ErrorActionPreference = "Stop"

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

# The app's own data folder (dev.omikhan.textexplainer), and the package's private folder
# that Windows may redirect it into.
$plainData = Join-Path $env:LOCALAPPDATA "dev.omikhan.textexplainer"
function Find-AppFile($packageRoot, $name) {
  $direct = Get-ChildItem $plainData -Recurse -Filter $name -ErrorAction SilentlyContinue
  $packaged = if ($packageRoot) { Get-ChildItem $packageRoot -Recurse -Filter $name -ErrorAction SilentlyContinue }
  @($direct) + @($packaged) | Where-Object { $_ } | ForEach-Object { $_.FullName }
}

$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { $env:TEMP }
$testPackage = Join-Path $temp "Plainly-test.msix"
Copy-Item $Package $testPackage -Force

$cert = $null
$pkg = $null
$proc = $null
$packageRoot = $null
try {
  # Throwaway certificate whose subject matches the manifest's Publisher, trusted for packages.
  $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $Publisher `
    -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddDays(2)
  $password = [guid]::NewGuid().ToString()
  $pfx = Join-Path $temp "plainly-test.pfx"
  Export-PfxCertificate -Cert $cert -FilePath $pfx -Password (ConvertTo-SecureString $password -AsPlainText -Force) | Out-Null
  $cer = Join-Path $temp "plainly-test.cer"
  Export-Certificate -Cert $cert -FilePath $cer | Out-Null
  Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

  $signtool = Find-SdkTool "signtool.exe"
  & $signtool sign /fd SHA256 /f $pfx /p $password $testPackage
  if ($LASTEXITCODE -ne 0) { throw "signtool failed with $LASTEXITCODE" }
  Remove-Item $pfx
  if ($KeepSignedCopy) {
    New-Item -ItemType Directory -Force $KeepSignedCopy | Out-Null
    $base = [IO.Path]::GetFileNameWithoutExtension($Package)
    Copy-Item $testPackage (Join-Path $KeepSignedCopy "$base-test.msix")
    Copy-Item $cer (Join-Path $KeepSignedCopy "Plainly-test.cer")
  }

  Add-AppxPackage $testPackage
  $pkg = Get-AppxPackage -Name $IdentityName
  if (-not $pkg) { throw "The package installed, but Get-AppxPackage can't find $IdentityName" }
  Write-Host "Installed $($pkg.PackageFullName)"
  Write-Host "Install folder: $($pkg.InstallLocation)"
  $packageRoot = Join-Path $env:LOCALAPPDATA "Packages\$($pkg.PackageFamilyName)"

  foreach ($old in Find-AppFile $packageRoot "app.log") { Remove-Item $old -Force }

  # Start it the way the Start menu does, through Windows' activation manager (no Explorer
  # needed), so it runs with its package identity; starting the exe directly wouldn't.
  Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
[ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IApplicationActivationManager {
  int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string appUserModelId, [MarshalAs(UnmanagedType.LPWStr)] string arguments, int options, out uint processId);
  int ActivateForFile(IntPtr a, IntPtr b, [MarshalAs(UnmanagedType.LPWStr)] string c, out uint d);
  int ActivateForProtocol(IntPtr a, IntPtr b, out uint c);
}
[ComImport, Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C")]
class ApplicationActivationManager { }
public static class PackagedApp {
  public static uint Start(string aumid) {
    var manager = (IApplicationActivationManager)new ApplicationActivationManager();
    uint pid;
    Marshal.ThrowExceptionForHR(manager.ActivateApplication(aumid, null, 0, out pid));
    return pid;
  }
}
"@
  $aumid = "$($pkg.PackageFamilyName)!Plainly"
  $processId = [PackagedApp]::Start($aumid)
  $proc = Get-Process -Id $processId -ErrorAction SilentlyContinue
  if (-not $proc) { throw "Activating $aumid returned process $processId, which isn't running" }
  Write-Host "Running from $($proc.Path) (process $processId)"

  $deadline = (Get-Date).AddSeconds(60)
  $line = $null
  $log = $null
  while ((Get-Date) -lt $deadline -and -not $line) {
    if ($proc.HasExited) { throw "The app exited during startup with $($proc.ExitCode)" }
    foreach ($candidate in Find-AppFile $packageRoot "app.log") {
      $hit = Select-String -Path $candidate -Pattern "Plainly started" | Select-Object -First 1
      if ($hit) { $line = $hit; $log = $candidate; break }
    }
    if (-not $line) { Start-Sleep -Milliseconds 500 }
  }
  if (-not $line) { throw "No 'started' line in any app.log within 60 s" }
  Write-Host "Log is at: $log"
  Write-Host $line.Line
  foreach ($want in "engine_found=true", "dictionary=true", "packaged=true") {
    if ($line.Line -notmatch [regex]::Escape($want)) { throw "Expected $want" }
  }
  Start-Sleep -Seconds 5
  if ($proc.HasExited) { throw "The app exited after startup with $($proc.ExitCode)" }

  # The package's own Windows features answer inside it: the startup task from the manifest
  # (off until the person turns it on) and the Store licence (a test package isn't a trial,
  # so it is Full and nothing is limited).
  foreach ($want in @(
      @{ Pattern = "startup task read"; Expect = "on=false" },
      @{ Pattern = "Store licence read"; Expect = "license=Full" })) {
    $hit = Select-String -Path $log -Pattern $want.Pattern | Select-Object -First 1
    if (-not $hit) { throw "No '$($want.Pattern)' line in the log" }
    Write-Host $hit.Line
    if ($hit.Line -notmatch [regex]::Escape($want.Expect)) { throw "Expected $($want.Expect) on '$($want.Pattern)'" }
  }

  $settings = @(Find-AppFile $packageRoot "settings.json") + @(
    Get-ChildItem (Join-Path $env:APPDATA "dev.omikhan.textexplainer") -Filter settings.json -ErrorAction SilentlyContinue |
      ForEach-Object { $_.FullName })
  if ($settings) { $settings | ForEach-Object { Write-Host "Settings file: $_" } }
  else { Write-Host "No settings.json written yet (first run)" }

  Write-Host "MSIX smoke test passed"
} finally {
  # Report first, then clean up; a cleanup error must not hide the real failure.
  try {
    foreach ($name in "app.log", "panic.log") {
      foreach ($f in Find-AppFile $packageRoot $name) { Write-Host "--- $f ---"; Get-Content $f | Write-Host }
    }
    if ($proc -and $proc.HasExited -and $proc.ExitCode -ne 0) {
      Write-Host "--- Windows crash record ---"
      Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 2 -ErrorAction SilentlyContinue |
        ForEach-Object { Write-Host $_.TimeCreated; Write-Host $_.Message }
    }
    Get-Process Plainly, msedgewebview2, llama-server -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
    if ($pkg) { Remove-AppxPackage $pkg.PackageFullName -ErrorAction SilentlyContinue }
    if ($cert) {
      Get-ChildItem Cert:\LocalMachine\TrustedPeople, Cert:\CurrentUser\My |
        Where-Object { $_.Thumbprint -eq $cert.Thumbprint } |
        Remove-Item -ErrorAction SilentlyContinue
    }
  } catch {
    Write-Host "::warning::Cleanup failed: $_"
  }
}
