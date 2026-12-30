<#
.SYNOPSIS
    Builds and packages an unsigned Microsoft Store MSIX package for Lumora Island.
.DESCRIPTION
    Generates required Store tile PNGs from assets/brand/lumora-icon-512.png
    (150x150, 44x44, 50x50, 310x150), compiles lumora-overlay and lumora-control
    with Store auto-update compliance enabled, stages files into dist/msix/, and
    packs releases/windows/LumoraIsland-Store-<version>.msix via Windows SDK MakeAppx.exe.
#>
param(
    [string]$Version = "",
    [string]$Target = "",
    [switch]$Offline
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $RepoRoot

$prevStoreFlag = $env:LUMORA_STORE_BUILD

function Find-MakeAppx {
    $cmd = Get-Command "makeappx.exe" -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $kitsRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
    if (Test-Path $kitsRoot) {
        $found = Get-ChildItem -Path $kitsRoot -Filter "makeappx.exe" -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\makeappx\.exe$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }

    $cachedSdk = Join-Path $RepoRoot "dist\sdk\win-build-tools"
    if (Test-Path $cachedSdk) {
        $found = Get-ChildItem -Path $cachedSdk -Filter "makeappx.exe" -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\makeappx\.exe$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    return $null
}

function Install-CachedBuildTools {
    $sdkDir = Join-Path $RepoRoot "dist\sdk\win-build-tools"
    New-Item -ItemType Directory -Force -Path $sdkDir | Out-Null
    $zipPath = Join-Path $RepoRoot "dist\sdk\Microsoft.Windows.SDK.BuildTools.zip"
    Write-Host "==> Fetching official Microsoft.Windows.SDK.BuildTools for MakeAppx.exe..."
    $idx = Invoke-RestMethod -Uri "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.buildtools/index.json" -TimeoutSec 30
    $ver = $idx.versions | Select-Object -Last 1
    if (-not $ver) { throw "Could not resolve Microsoft.Windows.SDK.BuildTools version from NuGet." }
    $nupkgUrl = "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.buildtools/$ver/microsoft.windows.sdk.buildtools.$ver.nupkg"
    Invoke-WebRequest -Uri $nupkgUrl -OutFile $zipPath -TimeoutSec 120
    Expand-Archive -Path $zipPath -DestinationPath $sdkDir -Force
    Remove-Item -Path $zipPath -Force -ErrorAction SilentlyContinue
}

function New-ResizedTile {
    param(
        [string]$SourcePath,
        [string]$DestPath,
        [int]$CanvasW,
        [int]$CanvasH,
        [int]$IconW,
        [int]$IconH
    )
    Add-Type -AssemblyName System.Drawing
    $src = [System.Drawing.Image]::FromFile($SourcePath)
    $bmp = New-Object System.Drawing.Bitmap($CanvasW, $CanvasH, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $x = [int][Math]::Round(($CanvasW - $IconW) / 2.0)
    $y = [int][Math]::Round(($CanvasH - $IconH) / 2.0)
    $g.DrawImage($src, $x, $y, $IconW, $IconH)
    $bmp.Save($DestPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
    $src.Dispose()
}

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
    if ($Version -notmatch '^\d+\.\d+\.\d+$') {
        throw "Version '$Version' must follow Major.Minor.Patch format."
    }
    $MsixVersion = "$Version.0"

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

    Write-Host "==> Generating Microsoft Store tile PNGs from assets/brand/lumora-icon-512.png..."
    $iconSrc = Join-Path $RepoRoot "assets\brand\lumora-icon-512.png"
    if (-not (Test-Path $iconSrc)) { throw "Missing source icon: $iconSrc" }
    $assetsDir = Join-Path $RepoRoot "packaging\msix\Assets"
    New-Item -ItemType Directory -Force -Path $assetsDir | Out-Null

    New-ResizedTile -SourcePath $iconSrc -DestPath (Join-Path $assetsDir "Square150x150Logo.png") -CanvasW 150 -CanvasH 150 -IconW 150 -IconH 150
    New-ResizedTile -SourcePath $iconSrc -DestPath (Join-Path $assetsDir "Square44x44Logo.png")   -CanvasW 44  -CanvasH 44  -IconW 44  -IconH 44
    New-ResizedTile -SourcePath $iconSrc -DestPath (Join-Path $assetsDir "StoreLogo.png")         -CanvasW 50  -CanvasH 50  -IconW 50  -IconH 50
    New-ResizedTile -SourcePath $iconSrc -DestPath (Join-Path $assetsDir "Wide310x150Logo.png")   -CanvasW 310 -CanvasH 150 -IconW 116 -IconH 116

    Write-Host "==> Building Store-compliant binaries (LUMORA_STORE_BUILD=1)..."
    $env:LUMORA_STORE_BUILD = "1"
    & cargo @toolchainArgs build --release @targetArgs @offlineArgs -p lumora-overlay -p lumora-control
    if ($LASTEXITCODE -ne 0) { throw "Failed building release binaries for MSIX." }

    $msixStage = Join-Path $RepoRoot "dist\msix"
    if (Test-Path $msixStage) { Remove-Item -Path $msixStage -Recurse -Force }
    New-Item -ItemType Directory -Force -Path (Join-Path $msixStage "Assets") | Out-Null

    Copy-Item (Join-Path $targetBinDir "lumora-control.exe") (Join-Path $msixStage "lumora-control.exe") -Force
    Copy-Item (Join-Path $targetBinDir "lumora-overlay.exe") (Join-Path $msixStage "lumora-overlay.exe") -Force
    Copy-Item (Join-Path $assetsDir "*.png") (Join-Path $msixStage "Assets") -Force

    $manifestSrc = Join-Path $RepoRoot "packaging\msix\AppxManifest.xml"
    $manifestRaw = Get-Content -Path $manifestSrc -Raw -Encoding UTF8
    $manifestOut = ([regex]'(?s)(<Identity\b[^>]*?\bVersion=")\d+\.\d+\.\d+\.\d+(")').Replace(
        $manifestRaw,
        { param($m) $m.Groups[1].Value + $MsixVersion + $m.Groups[2].Value },
        1
    )
    [System.IO.File]::WriteAllText((Join-Path $msixStage "AppxManifest.xml"), $manifestOut, [System.Text.UTF8Encoding]::new($false))

    $makeAppx = Find-MakeAppx
    if (-not $makeAppx) {
        if ($Offline) {
            throw "Windows SDK MakeAppx.exe not found locally and -Offline prevented downloading Microsoft.Windows.SDK.BuildTools."
        }
        Install-CachedBuildTools
        $makeAppx = Find-MakeAppx
    }
    if (-not $makeAppx) {
        throw "Could not locate MakeAppx.exe to package MSIX."
    }

    $releaseDir = Join-Path $RepoRoot "releases\windows"
    New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null
    Get-ChildItem -Path $releaseDir -Filter "LumoraIsland-Store-*.msix" -ErrorAction SilentlyContinue | Remove-Item -Force

    $msixName = "LumoraIsland-Store-$Version.msix"
    $msixOut = Join-Path $releaseDir $msixName

    Write-Host "==> Packing unsigned Store MSIX ($msixName) using MakeAppx.exe..."
    & $makeAppx pack /o /d $msixStage /p $msixOut
    if ($LASTEXITCODE -ne 0) { throw "MakeAppx.exe failed packing $msixName." }

    $msixHash = (Get-FileHash $msixOut -Algorithm SHA256).Hash.ToLower()
    $msixItem = Get-Item $msixOut
    Write-Host ""
    Write-Host "==> Packaged unsigned Microsoft Store MSIX:"
    Write-Host ("    File   : {0}" -f $msixItem.FullName)
    Write-Host ("    Size   : {0} bytes ({1} MB)" -f $msixItem.Length, [math]::Round($msixItem.Length / 1MB, 2))
    Write-Host ("    SHA-256: {0}" -f $msixHash)
}
finally {
    if ($null -eq $prevStoreFlag) {
        Remove-Item Env:\LUMORA_STORE_BUILD -ErrorAction SilentlyContinue
    } else {
        $env:LUMORA_STORE_BUILD = $prevStoreFlag
    }
    Pop-Location
}
