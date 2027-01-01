param(
    [string]$Version = "0.6.0"
)

$ErrorActionPreference = "Stop"

if (-not (Get-Command wingetcreate -ErrorAction SilentlyContinue)) {
    Write-Host "Installing Microsoft WinGetCreate..." -ForegroundColor Gray
    winget install -e --id Microsoft.WingetCreate --accept-source-agreements --accept-package-agreements
}

$msiUrl = "https://github.com/barkns/SoloDPI/releases/download/v$Version/SoloDPI-v$Version-x64.msi"
$setupUrl = "https://github.com/barkns/SoloDPI/releases/download/v$Version/SoloDPI-v$Version-Setup.exe"

Write-Host "Generating official microsoft/winget-pkgs manifests for SoloDPI v$Version..." -ForegroundColor White
Write-Host "Primary MSI URL:   $msiUrl" -ForegroundColor Gray
Write-Host "Inno Setup URL:    $setupUrl" -ForegroundColor Gray
Write-Host ""
Write-Host "Tip: On your first PR to microsoft/winget-pkgs, click Microsoft's one-time CLA link in the PR comments." -ForegroundColor Yellow

wingetcreate new $msiUrl
