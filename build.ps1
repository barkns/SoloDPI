$ErrorActionPreference = "Stop"
$projDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) {
    $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vcvars = $null
if (Test-Path $vswhere) {
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
    if ($vsPath) {
        $candidate = Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat"
        if (Test-Path $candidate) { $vcvars = $candidate }
    }
}

$env:RUSTFLAGS = "--remap-path-prefix=$($env:USERPROFILE)=/build --remap-path-prefix=$projDir=/src"
Write-Host "Building SoloDPI (release)..." -ForegroundColor Gray
if ($vcvars) {
    cmd /c "`"$vcvars`" >nul && `"$cargo`" build --release --manifest-path `"$projDir\Cargo.toml`""
} else {
    & $cargo build --release --manifest-path (Join-Path $projDir "Cargo.toml")
}

if ($LASTEXITCODE -ne 0) {
    throw "Build failed (exit code: $LASTEXITCODE)"
}

$distDir = Join-Path $projDir "dist"
New-Item -ItemType Directory -Force -Path $distDir | Out-Null
Copy-Item (Join-Path $projDir "target\release\SoloDPI.exe") (Join-Path $distDir "SoloDPI.exe") -Force
Write-Host "Ready: $distDir\SoloDPI.exe" -ForegroundColor White

$iscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    (Get-Command iscc -ErrorAction SilentlyContinue).Source
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

if ($iscc -and (Test-Path (Join-Path $distDir "WinDivert.dll")) -and (Test-Path (Join-Path $distDir "WinDivert64.sys"))) {
    Write-Host "Building SoloDPI Setup installer..." -ForegroundColor Gray
    & $iscc (Join-Path $projDir "installer\SoloDPI.iss")
}
