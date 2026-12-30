<#
.SYNOPSIS
    Builds and packages Lumora Island Windows release deliverables.
.DESCRIPTION
    Compiles lumora-core, lumora-overlay, lumora-control, and lumora-setup in
    optimized release mode (opt-level=3, LTO, single codegen unit, stripped symbols),
    verifies core unit tests, and outputs versioned Setup Installer and Standalone
    Portable executables under releases/windows/.
#>
param(
    [string]$Version = "",
    [string]$Target = "",
    [switch]$Offline
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $RepoRoot
Remove-Item Env:\LUMORA_STORE_BUILD -ErrorAction SilentlyContinue

try {
    if ([string]::IsNullOrWhiteSpace($Version)) {
        $cargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not determine workspace version from Cargo.toml."
        }
    }
    $Version = $Version.TrimStart("v", "V")

    $toolchainArgs = @()
    $targetArgs = @()
    $targetBinDir = Join-Path $RepoRoot "target\release"
    if (-not [string]::IsNullOrWhiteSpace($Target)) {
        $targetArgs = @("--target", $Target)
        $targetBinDir = Join-Path $RepoRoot "target\$Target\release"
    } else {
        $activeTc = (& rustup show active-toolchain 2>$null) -join " "
        if ($activeTc -match "gnullvm" -and -not (Get-Command "x86_64-w64-mingw32-clang" -ErrorAction SilentlyContinue)) {
            $installedTcs = (& rustup toolchain list 2>$null) -join "`n"
            if ($installedTcs -match "stable-x86_64-pc-windows-gnu") {
                $toolchainArgs = @("+stable-x86_64-pc-windows-gnu")
            }
        }
    }

    $offlineArgs = @()
    if ($Offline) {
        $offlineArgs = @("--offline")
    }

    Write-Host "==> Running lumora-core unit tests..."
    & cargo @toolchainArgs test -p lumora-core @targetArgs @offlineArgs
    if ($LASTEXITCODE -ne 0) { throw "lumora-core unit tests failed." }

    Write-Host "==> Building release binaries (lumora-overlay, lumora-control)..."
    & cargo @toolchainArgs build --release @targetArgs @offlineArgs -p lumora-overlay -p lumora-control
    if ($LASTEXITCODE -ne 0) { throw "Failed building lumora-overlay / lumora-control." }

    $stageDir = Join-Path $RepoRoot "dist\stage"
    New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
    Copy-Item (Join-Path $targetBinDir "lumora-overlay.exe") (Join-Path $stageDir "lumora-overlay.exe") -Force
    Copy-Item (Join-Path $targetBinDir "lumora-control.exe") (Join-Path $stageDir "lumora-control.exe") -Force

    Write-Host "==> Building branded Setup Installer (lumora-setup)..."
    $env:LUMORA_STAGE_DIR = $stageDir
    & cargo @toolchainArgs build --release @targetArgs @offlineArgs -p lumora-setup
    if ($LASTEXITCODE -ne 0) { throw "Failed building lumora-setup." }

    $releaseDir = Join-Path $RepoRoot "releases\windows"
    New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null
    Get-ChildItem -Path $releaseDir -File -ErrorAction SilentlyContinue | Remove-Item -Force

    $setupName = "LumoraIsland-Setup-$Version.exe"
    $portableName = "LumoraIsland-Portable-$Version.exe"

    $setupOut = Join-Path $releaseDir $setupName
    $portableOut = Join-Path $releaseDir $portableName

    Copy-Item (Join-Path $targetBinDir "lumora-setup.exe") $setupOut -Force
    Copy-Item (Join-Path $targetBinDir "lumora-control.exe") $portableOut -Force

    $setupHash = (Get-FileHash $setupOut -Algorithm SHA256).Hash.ToLower()
    $portableHash = (Get-FileHash $portableOut -Algorithm SHA256).Hash.ToLower()

    Write-Host ""
    Write-Host "==> Packaged Lumora Island v$Version deliverables:"
    Get-ChildItem -Path $releaseDir | Select-Object Name, Length | Format-Table -AutoSize
    Write-Host "SHA-256 ($setupName): $setupHash"
    Write-Host "SHA-256 ($portableName): $portableHash"
}
finally {
    Pop-Location
}
