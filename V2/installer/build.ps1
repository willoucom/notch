<#
.SYNOPSIS
    Builds the release executable of V2 and its installer.

.DESCRIPTION
    Takes the version from the [package] section of V2/Cargo.toml. Requires
    Inno Setup 6 (docs/installation.md). Output:
    V2\target\installer\notch-setup-<version>.exe.

.EXAMPLE
    ./V2/installer/build.ps1
#>

$ErrorActionPreference = 'Stop'
$crate = Split-Path $PSScriptRoot -Parent
$manifest = Join-Path $crate 'Cargo.toml'

$version = $null
$inPackage = $false
foreach ($line in Get-Content $manifest) {
    if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = $Matches[1] -eq 'package'; continue }
    if ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $version = $Matches[1]; break }
}
if (-not $version) { throw "No version found in the [package] section of $manifest." }

cargo build --release --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed ($LASTEXITCODE)." }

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

& $iscc "/DAppVersion=$version" (Join-Path $PSScriptRoot 'notch.iss')
if ($LASTEXITCODE -ne 0) { throw "ISCC failed ($LASTEXITCODE)." }

Write-Host "Installer: $(Join-Path $crate "target\installer\notch-setup-$version.exe")"
