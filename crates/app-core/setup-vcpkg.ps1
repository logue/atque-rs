# Installs the C/C++ libraries listed in vcpkg/packages.txt (Windows).
#
# Usage: .\setup-vcpkg.ps1 [-Triplet arm64-windows-static-release]

param(
    [string]$VcpkgRoot = $env:VCPKG_ROOT,
    [string]$Triplet = "x64-windows-static-release"
)

$projectRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")

# Ports to install, without comments and blank lines
$packages = @(Get-Content (Join-Path $projectRoot "vcpkg\packages.txt") |
    ForEach-Object { ($_ -replace '#.*$', '').Trim() } |
    Where-Object { $_ })

if ($packages.Count -eq 0) {
    Write-Host "No libraries are listed in vcpkg\packages.txt; nothing to install." -ForegroundColor Green
    exit 0
}

# GitHub Actions runners provide VCPKG_INSTALLATION_ROOT
if (-not $VcpkgRoot) { $VcpkgRoot = $env:VCPKG_INSTALLATION_ROOT }

Write-Host "=== vcpkg Setup ===" -ForegroundColor Cyan

# Check if vcpkg is installed
if (-not $VcpkgRoot) {
    Write-Host "ERROR: VCPKG_ROOT environment variable is not set" -ForegroundColor Red
    Write-Host "Please install vcpkg and set VCPKG_ROOT:" -ForegroundColor Yellow
    Write-Host "  1. git clone https://github.com/Microsoft/vcpkg.git" -ForegroundColor Yellow
    Write-Host "  2. cd vcpkg && .\bootstrap-vcpkg.bat" -ForegroundColor Yellow
    Write-Host "  3. Set VCPKG_ROOT environment variable to vcpkg directory" -ForegroundColor Yellow
    exit 1
}

$vcpkgExe = Join-Path $VcpkgRoot "vcpkg.exe"
if (-not (Test-Path $vcpkgExe)) {
    Write-Host "ERROR: vcpkg.exe not found at $vcpkgExe" -ForegroundColor Red
    Write-Host "Please run bootstrap-vcpkg.bat first" -ForegroundColor Yellow
    exit 1
}

Write-Host "Found vcpkg at: $vcpkgExe" -ForegroundColor Green
Write-Host "Using triplet: $Triplet" -ForegroundColor Green
Write-Host ""

# The `vcpkg` crate reads only %VCPKG_ROOT%\installed, so use classic mode.
& $vcpkgExe install --classic `
    "--vcpkg-root=$VcpkgRoot" `
    "--triplet=$Triplet" `
    "--overlay-triplets=$(Join-Path $projectRoot 'vcpkg\triplets')" `
    $packages
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Applies to builds started from this PowerShell session
$env:VCPKG_ROOT = $VcpkgRoot
$env:VCPKGRS_TRIPLET = $Triplet

# Pass the settings on to later steps in GitHub Actions
if ($env:GITHUB_ENV) {
    Add-Content $env:GITHUB_ENV "VCPKG_ROOT=$VcpkgRoot"
    Add-Content $env:GITHUB_ENV "VCPKGRS_TRIPLET=$Triplet"
}

Write-Host "=== Setup Complete ===" -ForegroundColor Cyan
Write-Host "To build from another session, set these variables first:" -ForegroundColor Yellow
Write-Host "  `$env:VCPKG_ROOT = `"$VcpkgRoot`"" -ForegroundColor Yellow
Write-Host "  `$env:VCPKGRS_TRIPLET = `"$Triplet`"" -ForegroundColor Yellow
