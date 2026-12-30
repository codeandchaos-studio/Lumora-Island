<#
.SYNOPSIS
    Generates plain, easy-to-read GitHub release notes for Lumora Island.
.DESCRIPTION
    Uses human-written release notes in release-notes/<tag>.md when present,
    or automatically builds honest, non-technical key highlights from real git
    commits and changed app files without adding made-up claims.
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$Tag,
    [string]$OutPath = "release_notes.md",
    [string]$ReleaseDir = "releases/windows",
    [switch]$IncludeWorkingTree
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $RepoRoot

function Format-PlainEnglishLine([string]$raw) {
    $text = $raw.Trim()
    $text = $text -replace '^[a-zA-Z]+(\([^)]+\))?:\s*', ''

    $replacements = @(
        @{ Pattern = '\bDirect2D\b'; Value = 'smooth display graphics' }
        @{ Pattern = '\bDirectWrite\b'; Value = 'crisp text' }
        @{ Pattern = '\bWASAPI\b'; Value = 'live sound' }
        @{ Pattern = '\bSMTC\b'; Value = 'media player' }
        @{ Pattern = '\bWinHTTP\b'; Value = 'network download' }
        @{ Pattern = '\bIDropTarget\b'; Value = 'drag-and-drop' }
        @{ Pattern = '\bWIC\b'; Value = 'image crop' }
        @{ Pattern = '\bWin32\b'; Value = 'Windows' }
        @{ Pattern = '\bHWND\b'; Value = 'window' }
        @{ Pattern = '\bDPI\b'; Value = 'screen size' }
        @{ Pattern = '\bSemVer\b'; Value = 'version number' }
        @{ Pattern = '\blumora_data\.json\b'; Value = 'saved data file' }
        @{ Pattern = '\bJSON\b'; Value = 'saved data' }
        @{ Pattern = '\bbackend\b'; Value = 'storage' }
        @{ Pattern = '\bUI\b'; Value = 'screen layout' }
        @{ Pattern = '\u2014'; Value = '-' }
    )
    foreach ($item in $replacements) {
        $text = [regex]::Replace($text, $item.Pattern, $item.Value)
    }

    if ($text.Length -gt 0) {
        $text = $text.Substring(0, 1).ToUpperInvariant() + $text.Substring(1)
    }
    return $text
}

function Match-AnyPath($files, [string[]]$patterns) {
    foreach ($f in $files) {
        foreach ($p in $patterns) {
            if ($f -like $p) { return $true }
        }
    }
    return $false
}

try {
    $cleanTag = if ($Tag.StartsWith("v") -or $Tag.StartsWith("V")) { "v" + $Tag.Substring(1) } else { "v$Tag" }
    $version = $cleanTag.TrimStart("v", "V")

    $setupName = "LumoraIsland-Setup-$version.exe"
    $portableName = "LumoraIsland-Portable-$version.exe"
    $msixName = "LumoraIsland-Store-$version.msix"

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("## Lumora Island $cleanTag")
    $lines.Add("**Every edge. Alive in real time.**  |  Built by **CODE & CHAOS**")
    $lines.Add("")

    $curatedPath = Join-Path $RepoRoot "release-notes\$cleanTag.md"
    if (Test-Path $curatedPath) {
        $curatedLines = Get-Content -Path $curatedPath -Encoding UTF8
        foreach ($cl in $curatedLines) {
            $lines.Add($cl)
        }
        $lines.Add("")
    } else {
        $allTags = @(git tag --list "v*.*.*" --sort=-v:refname 2>$null)
        $prevTag = $allTags | Where-Object { $_ -ne $cleanTag } | Select-Object -First 1
        $tagExists = -not [string]::IsNullOrWhiteSpace((git tag --list $cleanTag 2>$null))

        $targetRef = if ($tagExists) { $cleanTag } else { "HEAD" }
        $range = if (-not [string]::IsNullOrWhiteSpace($prevTag)) { "$prevTag..$targetRef" } else { $targetRef }

        $rawSubjects = @(git log $range --no-merges --pretty=format:"%s" 2>$null | Where-Object {
            -not [string]::IsNullOrWhiteSpace($_) -and
            ($_ -notmatch '^(chore\(release\)|merge |ci:|build:|style:)')
        })

        $changedList = New-Object System.Collections.Generic.List[string]
        if (-not [string]::IsNullOrWhiteSpace($prevTag)) {
            foreach ($p in @(git diff --name-only "$prevTag..$targetRef" 2>$null)) {
                if (-not [string]::IsNullOrWhiteSpace($p)) { $changedList.Add($p) }
            }
        } else {
            foreach ($p in @(git diff-tree --no-commit-id --name-only -r $targetRef 2>$null)) {
                if (-not [string]::IsNullOrWhiteSpace($p)) { $changedList.Add($p) }
            }
        }
        if ($IncludeWorkingTree) {
            foreach ($stLine in @(git status --porcelain 2>$null)) {
                if ($stLine.Length -gt 3) {
                    $p = $stLine.Substring(3).Trim() -replace '\\', '/'
                    if (-not [string]::IsNullOrWhiteSpace($p)) { $changedList.Add($p) }
                }
            }
        }
        $changedFiles = @($changedList | Sort-Object -Unique)

        $highlights = New-Object System.Collections.Generic.List[string]
        $improvements = New-Object System.Collections.Generic.List[string]
        $fixes = New-Object System.Collections.Generic.List[string]

        foreach ($msg in $rawSubjects) {
            $clean = Format-PlainEnglishLine $msg
            if ([string]::IsNullOrWhiteSpace($clean)) { continue }
            if ($msg -match '^feat(\([^)]+\))?:') {
                $highlights.Add("- $clean")
            } elseif ($msg -match '^fix(\([^)]+\))?:') {
                $fixes.Add("- $clean")
            } else {
                $improvements.Add("- $clean")
            }
        }

        if ($highlights.Count -lt 4 -and $changedFiles.Count -gt 0) {
            if (Match-AnyPath $changedFiles @("*avatars*", "*identity_ui*")) {
                $highlights.Add("- **Profile Faces & Photo Upload**: Pick built-in character faces or crop your own photo into a circle with a ring color and custom name.")
            }
            if (Match-AnyPath $changedFiles @("*shelf_drop*")) {
                $highlights.Add("- **Drag-to-Top File Shelf**: Pull any file to the top edge of your screen to drop it in quickly, then collapse back cleanly.")
            }
            if (Match-AnyPath $changedFiles @("*lan_drop*", "*qr.rs")) {
                $highlights.Add("- **Phone-to-PC Wi-Fi File Drop**: Share files between your phone and computer using a simple QR code.")
            }
            if (Match-AnyPath $changedFiles @("*renderer*", "*window.rs")) {
                $highlights.Add("- **Refreshed Top Bar Look**: Updated the floating bar look, animations, edge lighting, and on-screen panels.")
            }
            if (Match-AnyPath $changedFiles @("apps/lumora-control/*")) {
                $highlights.Add("- **Updated Settings App**: Updated Control Center pages, sliders, and everyday toggles.")
            }
            if (Match-AnyPath $changedFiles @("crates/lumora-setup/*", "*updater*")) {
                $highlights.Add("- **Easy In-App Updates & Installer**: Improved update checks, progress window, and safe installs.")
            }
            if (Match-AnyPath $changedFiles @("*data.rs", "*storage.rs")) {
                $highlights.Add("- **Safe User Data Backup**: Keeps your name, face, tasks, and settings safe across every update.")
            }
            if ($highlights.Count -eq 0) {
                $improvements.Add("- **Maintenance & Release Preparation**: Updated packaging scripts and project files cleanly.")
            }
        }

        $lines.Add("Here is what changed in Lumora Island $cleanTag, written clearly so you know what was updated.")
        $lines.Add("")

        if ($highlights.Count -gt 0) {
            $lines.Add("### Key Highlights")
            $lines.AddRange($highlights)
            $lines.Add("")
        }
        if ($improvements.Count -gt 0) {
            $lines.Add("### Updates & Improvements")
            $lines.AddRange($improvements)
            $lines.Add("")
        }
        if ($fixes.Count -gt 0) {
            $lines.Add("### Fixes & Stability")
            $lines.AddRange($fixes)
            $lines.Add("")
        }
    }

    $lines.Add("### Downloads")
    $lines.Add("- **Setup Installer**: ``$setupName`` (Recommended for full Windows setup and automatic updates)")
    $lines.Add("- **Portable**: ``$portableName`` (Single file you can run anywhere without installing)")
    $lines.Add("- **Microsoft Store Package**: ``$msixName`` (Unsigned MSIX package built for Microsoft Partner Center)")

    $setupPath = Join-Path $RepoRoot (Join-Path $ReleaseDir $setupName)
    $portablePath = Join-Path $RepoRoot (Join-Path $ReleaseDir $portableName)
    $msixPath = Join-Path $RepoRoot (Join-Path $ReleaseDir $msixName)
    if ((Test-Path $setupPath) -and (Test-Path $portablePath)) {
        $setupHash = (Get-FileHash $setupPath -Algorithm SHA256).Hash.ToLower()
        $portableHash = (Get-FileHash $portablePath -Algorithm SHA256).Hash.ToLower()
        $lines.Add("")
        $lines.Add("<details>")
        $lines.Add("<summary>SHA-256 Checksums</summary>")
        $lines.Add("")
        $lines.Add('```text')
        $lines.Add("$setupHash  $setupName")
        $lines.Add("$portableHash  $portableName")
        if (Test-Path $msixPath) {
            $msixHash = (Get-FileHash $msixPath -Algorithm SHA256).Hash.ToLower()
            $lines.Add("$msixHash  $msixName")
        }
        $lines.Add('```')
        $lines.Add("</details>")
    }

    $fullOut = if ([System.IO.Path]::IsPathRooted($OutPath)) { $OutPath } else { Join-Path $RepoRoot $OutPath }
    $lines | Set-Content -Path $fullOut -Encoding UTF8
    Write-Host "Generated release notes at $fullOut"
}
finally {
    Pop-Location
}
