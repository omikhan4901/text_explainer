# Installs the test-signed Store package on this PC, to try it before submitting it
# (docs/testing/store.md). Run it from the unzipped "Plainly-msix-test" artifact folder:
#   powershell -ExecutionPolicy Bypass -File .\install-test-msix.ps1
#   powershell -ExecutionPolicy Bypass -File .\install-test-msix.ps1 -Uninstall
# Windows installs a package only when it trusts the signer, so this trusts the throwaway
# certificate the build signed it with (its private key was deleted on the build machine).
# That step asks for administrator rights; the package itself installs for you. -Uninstall
# removes the test package and the trust again. A copy installed from the Microsoft Store is
# never touched. Works in Windows PowerShell 5.1.
param([switch]$Uninstall)
$ErrorActionPreference = "Stop"

$cerPath = Join-Path $PSScriptRoot "Plainly-test.cer"
$package = Get-ChildItem $PSScriptRoot -Filter "*-test.msix" | Select-Object -First 1
if (-not (Test-Path $cerPath) -or -not $package) {
  throw "Run this from the unzipped Plainly-msix-test folder: Plainly-test.cer and a *-test.msix must be next to it."
}

# The package's identity, read from its own manifest.
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($package.FullName)
try {
  $reader = New-Object IO.StreamReader($zip.GetEntry("AppxManifest.xml").Open())
  try { [xml]$manifest = $reader.ReadToEnd() } finally { $reader.Close() }
} finally { $zip.Dispose() }
$name = $manifest.Package.Identity.Name
$thumbprint = (New-Object Security.Cryptography.X509Certificates.X509Certificate2($cerPath)).Thumbprint
$trusted = "Cert:\LocalMachine\TrustedPeople\$thumbprint"

# Runs one command as administrator (Windows asks first) and fails if it did.
function Invoke-Elevated([string]$command) {
  $p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden `
    -ArgumentList "-NoProfile", "-Command", "`$ErrorActionPreference='Stop'; $command"
  if ($p.ExitCode -ne 0) { throw "The administrator step failed ($($p.ExitCode)): $command" }
}

$installed = @(Get-AppxPackage -Name $name)
$test = @($installed | Where-Object { $_.SignatureKind -ne "Store" })

if ($Uninstall) {
  foreach ($pkg in $test) {
    Get-Process Plainly, llama-server -ErrorAction SilentlyContinue |
      Where-Object { $_.Path -and $_.Path.StartsWith($pkg.InstallLocation) } |
      Stop-Process -Force
    Remove-AppxPackage $pkg.PackageFullName
    Write-Host "Removed $($pkg.PackageFullName)"
  }
  if (-not $test) { Write-Host "No test copy of Plainly is installed." }
  # Every build signs with a new throwaway certificate: remove all of them (self-signed, for
  # this publisher), not only this folder's. The Store's own signature is never one of these.
  $publisher = $manifest.Package.Identity.Publisher
  $old = @(Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object { $_.Subject -eq $publisher -and $_.Issuer -eq $_.Subject })
  if ($old) {
    $list = ($old | ForEach-Object { "'$($_.PSPath)'" }) -join ","
    Invoke-Elevated "Remove-Item $list"
    Write-Host "Windows no longer trusts the test certificates ($($old.Count))."
  }
  return
}

if ($installed | Where-Object { $_.SignatureKind -eq "Store" }) {
  throw "Plainly from the Microsoft Store is installed. Uninstall it first (Settings, Apps, Installed apps); it and the test copy can't be installed together."
}
$github = Get-Process Plainly -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path -notlike "*\WindowsApps\*" }
if ($github) {
  throw "Plainly from GitHub is running. Quit it first (its tray icon, Quit Plainly): two copies would both want the shortcut."
}

if (-not (Test-Path $trusted)) {
  Invoke-Elevated "Import-Certificate -FilePath '$cerPath' -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null"
  Write-Host "Windows now trusts the test certificate ($thumbprint)."
}
# A test copy already installed is updated in place, so its settings and models stay (also
# when this build's number is lower); a running one is closed first.
Add-AppxPackage $package.FullName -ForceUpdateFromAnyVersion -ForceApplicationShutdown
$pkg = Get-AppxPackage -Name $name
Write-Host "Installed $($pkg.PackageFullName)."
Write-Host "Start Plainly from the Start menu. Its data is in $env:LOCALAPPDATA\Packages\$($pkg.PackageFamilyName)"
