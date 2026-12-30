<#
.SYNOPSIS
    Zero-touch semantic release trigger for Lumora Island.
.DESCRIPTION
    Automatically calculates the next semantic version (patch, minor, major, current,
    or explicit X.Y.Z), updates workspace manifests and product documentation,
    commits all pending work, tags vX.Y.Z, and pushes main + tag to origin so
    GitHub Actions builds and publishes the release automatically.
.EXAMPLE
    .\release patch
    .\release minor
    .\release major
    .\release current
#>
param(
    [Parameter(Position = 0)]
    [string]$Bump = "patch",
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"

function Invoke-Checked {
    param(
        [Parameter(Mandatory = $true)][scriptblock]$Command,
        [string]$FailureMessage = "Command failed."
    )
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $Command
        $code = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $prevPref
    }
    if ($code -ne 0) {
        throw $FailureMessage
    }
}

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $RepoRoot

try {
    $cargoTomlPath = Join-Path $RepoRoot "Cargo.toml"
    $cargoToml = Get-Content $cargoTomlPath -Raw
    if ($cargoToml -notmatch '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"') {
        throw "Could not parse workspace version from Cargo.toml."
    }

    $curMajor = [int]$Matches[1]
    $curMinor = [int]$Matches[2]
    $curPatch = [int]$Matches[3]
    $curVersion = "$curMajor.$curMinor.$curPatch"

    switch ($Bump.ToLowerInvariant()) {
        "patch" { $nextVersion = "$curMajor.$curMinor.$($curPatch + 1)" }
        "minor" { $nextVersion = "$curMajor.$($curMinor + 1).0" }
        "major" { $nextVersion = "$($curMajor + 1).0.0" }
        "current" { $nextVersion = $curVersion }
        default {
            $clean = $Bump.TrimStart("v", "V")
            if ($clean -notmatch '^\d+\.\d+\.\d+$') {
                throw "Unsupported bump argument '$Bump'. Use patch, minor, major, current, or X.Y.Z."
            }
            $nextVersion = $clean
        }
    }

    $tagName = "v$nextVersion"

    $existingLocal = git tag --list $tagName
    if ($existingLocal) {
        throw "Tag $tagName already exists locally. Use patch, minor, or major to advance from $curVersion."
    }

    Write-Host "==> Preparing Lumora Island release $tagName (from $curVersion)..."

    if ($DryRun) {
        Write-Host "==> Dry run complete. Planned tag: $tagName"
        return
    }

    if ($nextVersion -ne $curVersion) {
        # Update workspace version in Cargo.toml (inherited by core, overlay, control, setup)
        $updatedToml = ([regex]'(?m)^version\s*=\s*"\d+\.\d+\.\d+"').Replace(
            $cargoToml,
            "version = `"$nextVersion`"",
            1
        )
        Set-Content -Path $cargoTomlPath -Value $updatedToml -NoNewline -Encoding UTF8

        # Refresh Cargo.lock cleanly without PowerShell treating Cargo stderr progress lines as exceptions
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        $tcFlag = ""
        $activeTc = (& rustup show active-toolchain 2>$null) -join " "
        if ($activeTc -match "gnullvm" -and -not (Get-Command "x86_64-w64-mingw32-clang" -ErrorAction SilentlyContinue)) {
            $installedTcs = (& rustup toolchain list 2>$null) -join "`n"
            if ($installedTcs -match "stable-x86_64-pc-windows-gnu") {
                $tcFlag = "+stable-x86_64-pc-windows-gnu "
            }
        }
        & cmd.exe /c "cargo ${tcFlag}update --workspace --offline >nul 2>&1"
        $cargoCode = $LASTEXITCODE
        if ($cargoCode -ne 0) {
            & cmd.exe /c "cargo ${tcFlag}metadata --format-version 1 --offline >nul 2>&1"
            $cargoCode = $LASTEXITCODE
        }
        if ($cargoCode -ne 0) {
            & cmd.exe /c "cargo ${tcFlag}metadata --format-version 1 >nul 2>&1"
            $cargoCode = $LASTEXITCODE
        }
        $ErrorActionPreference = $prevPref
        if ($cargoCode -ne 0) {
            throw "Failed updating Cargo.lock for version $nextVersion."
        }

        # Sync MSIX manifest Identity version only (never MinVersion)
        $manifestPath = Join-Path $RepoRoot "packaging\msix\AppxManifest.xml"
        if (Test-Path $manifestPath) {
            $manifest = Get-Content $manifestPath -Raw -Encoding UTF8
            $manifest = ([regex]'(?s)(<Identity\b[^>]*?\bVersion=")\d+\.\d+\.\d+\.\d+(")').Replace(
                $manifest,
                { param($m) $m.Groups[1].Value + "$nextVersion.0" + $m.Groups[2].Value },
                1
            )
            [System.IO.File]::WriteAllText($manifestPath, $manifest, [System.Text.UTF8Encoding]::new($false))
        }

        # Sync README product version and deliverable filenames
        $readmePath = Join-Path $RepoRoot "README.md"
        if (Test-Path $readmePath) {
            $readme = Get-Content $readmePath -Raw
            $readme = [regex]::Replace($readme, 'Lumora Island \(v\d+\.\d+\.\d+\)', "Lumora Island (v$nextVersion)")
            $readme = [regex]::Replace($readme, 'Lumora Island \(`v\d+\.\d+\.\d+`\)', "Lumora Island (``v$nextVersion``)")
            $readme = [regex]::Replace($readme, 'VERSION-v\d+\.\d+\.\d+', "VERSION-v$nextVersion")
            $readme = [regex]::Replace($readme, 'LumoraIsland-Setup-\d+\.\d+\.\d+\.exe', "LumoraIsland-Setup-$nextVersion.exe")
            $readme = [regex]::Replace($readme, 'LumoraIsland-Portable-\d+\.\d+\.\d+\.exe', "LumoraIsland-Portable-$nextVersion.exe")
            Set-Content -Path $readmePath -Value $readme -NoNewline -Encoding UTF8
        }
    }

    Invoke-Checked { & git add -A } "git add failed."
    $pending = & git status --porcelain
    if (-not [string]::IsNullOrWhiteSpace(($pending -join "`n"))) {
        Invoke-Checked { & git commit -m "chore(release): $tagName" } "git commit failed."
    }

    Invoke-Checked { & git tag -a $tagName -m "Lumora Island $tagName" } "git tag failed."
    Invoke-Checked { & git push origin main } "git push origin main failed."
    Invoke-Checked { & git push origin $tagName } "git push origin $tagName failed."

    Write-Host ""
    Write-Host "==> Released $tagName!"
    Write-Host "    GitHub Actions is now compiling LumoraIsland-Setup-$nextVersion.exe and LumoraIsland-Portable-$nextVersion.exe."
    Write-Host "    Track progress at: https://github.com/codeandchaos-studio/Lumora-Island/actions"
}
finally {
    Pop-Location
}
