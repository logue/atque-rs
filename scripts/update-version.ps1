#!/usr/bin/env pwsh
# Update version across package.json, tauri.conf.json, and Cargo.toml from app.env

param(
    [string]$EnvPath = "../app.env"
)

$ErrorActionPreference = "Stop"

Write-Host "Reading version from .env..." -ForegroundColor Cyan

# Read version from app.env
if (-not (Test-Path $EnvPath)) {
    Write-Error "Error: app.env file not found at $EnvPath"
    exit 1
}

$version = ""
$identifier = ""
$envContent = Get-Content $EnvPath
foreach ($line in $envContent) {
    if ($line -match "^VERSION=(.+)$") {
        $version = $Matches[1].Trim()
    }
    if ($line -match "^APP_IDENTIFIER=(.+)$") {
        $identifier = $Matches[1].Trim()
    }
}

if ([string]::IsNullOrEmpty($version)) {
    Write-Error "Error: VERSION not found in app.env"
    exit 1
}

Write-Host "Found version: $version" -ForegroundColor Green
if (-not [string]::IsNullOrEmpty($identifier)) {
    Write-Host "Found identifier: $identifier" -ForegroundColor Green
}

# Update app/ui/package.json
Write-Host "Updating app/ui/package.json..." -ForegroundColor Cyan
$packageJsonPath = "../app/ui/package.json"
if (Test-Path $packageJsonPath) {
    $packageJson = Get-Content $packageJsonPath -Raw | ConvertFrom-Json
    $packageJson.version = $version
    $packageJson | ConvertTo-Json -Depth 100 | Set-Content $packageJsonPath -Encoding UTF8
    Write-Host "✓ Updated app/ui/package.json to version $version" -ForegroundColor Green
} else {
    Write-Warning "Warning: $packageJsonPath not found"
}

# Update crates/app-core/tauri.conf.json
Write-Host "Updating crates/app-core/tauri.conf.json..." -ForegroundColor Cyan
$tauriConfPath = "../crates/app-core/tauri.conf.json"
if (Test-Path $tauriConfPath) {
    $tauriConf = Get-Content $tauriConfPath -Raw | ConvertFrom-Json
    $tauriConf.version = $version
    if (-not [string]::IsNullOrEmpty($identifier)) {
        $tauriConf.identifier = $identifier
    }
    $tauriConf | ConvertTo-Json -Depth 100 | Set-Content $tauriConfPath -Encoding UTF8
    Write-Host "✓ Updated crates/app-core/tauri.conf.json to version $version" -ForegroundColor Green
    if (-not [string]::IsNullOrEmpty($identifier)) {
        Write-Host "✓ Updated crates/app-core/tauri.conf.json identifier to $identifier" -ForegroundColor Green
    }
} else {
    Write-Warning "Warning: $tauriConfPath not found"
}

# Update crates/app-core/Cargo.toml
Write-Host "Updating crates/app-core/Cargo.toml..." -ForegroundColor Cyan
$cargoTomlPath = "../crates/app-core/Cargo.toml"
if (Test-Path $cargoTomlPath) {
    $cargoContent = Get-Content $cargoTomlPath -Raw
    $cargoContent = $cargoContent -replace 'version = "[^"]+"', "version = `"$version`""
    Set-Content $cargoTomlPath -Value $cargoContent -Encoding UTF8 -NoNewline
    Write-Host "✓ Updated crates/app-core/Cargo.toml to version $version" -ForegroundColor Green
} else {
    Write-Warning "Warning: $cargoTomlPath not found"
}

Write-Host "`nVersion update complete! All files now use version $version" -ForegroundColor Green
