$ErrorActionPreference = "Stop"

if (-not $IsWindows -and $env:OS -ne "Windows_NT") {
  Write-Error "install:win must run on Windows."
}

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$BundleDir = Join-Path $RepoRoot "target\release\bundle\nsis"

Set-Location $RepoRoot

pnpm package:windows
if ($LASTEXITCODE -ne 0) {
  exit $LASTEXITCODE
}

$Installer = Get-ChildItem -Path $BundleDir -Filter "*-setup.exe" -File |
  Sort-Object LastWriteTime -Descending |
  Select-Object -First 1

if (-not $Installer) {
  Write-Error "Built installer not found in $BundleDir"
}

Start-Process -FilePath $Installer.FullName -Wait
Write-Host "Installer completed: $($Installer.FullName)"
