<#
.SYNOPSIS
    Builds the release executable and the Notch installer (spec INS).

.DESCRIPTION
    Takes the version from the [package] section of Cargo.toml unless -Version
    is given (CI passes the release tag's version, spec REL). Requires Inno
    Setup 6 (docs/installation.md). Output: dist\notch-setup-<version>.exe.

.EXAMPLE
    ./installer/build.ps1
#>
param(
    [string]$Version
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent

if (-not $Version) {
    $inPackage = $false
    foreach ($line in Get-Content (Join-Path $root 'app\Cargo.toml')) {
        if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = $Matches[1] -eq 'package'; continue }
        if ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $Version = $Matches[1]; break }
    }
    if (-not $Version) { throw 'No version found in the [package] section of Cargo.toml.' }
}
Write-Host "Notch $Version"

Push-Location (Join-Path $root 'app')
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed ($LASTEXITCODE)." }
} finally {
    Pop-Location
}

$iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
    $iscc = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) {
    throw 'Inno Setup 6 (ISCC.exe) not found. Install it with: winget install JRSoftware.InnoSetup'
}

& $iscc "/DAppVersion=$Version" (Join-Path $PSScriptRoot 'notch.iss')
if ($LASTEXITCODE -ne 0) { throw "ISCC failed ($LASTEXITCODE)." }

Write-Host "Installer: $(Join-Path $root "dist\notch-setup-$Version.exe")"
