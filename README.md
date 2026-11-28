<div align="center">
  <img src="assets/brand/lumora-banner.png" alt="Lumora Island" width="680" />
  <br />
  <h3>LUMORA ISLAND</h3>
  <p><strong>Every edge. Alive in real time.</strong></p>
  <p>Native Windows Top-Edge Notch &amp; Control Center by <strong>CODE &amp; CHAOS</strong> (<code>we build stuff.</code>)</p>

  <p>
    <img src="https://img.shields.io/badge/STUDIO-CODE%20%26%20CHAOS-272321?style=flat-square&labelColor=862F29" alt="Studio" />
    <img src="https://img.shields.io/badge/PLATFORM-WINDOWS%2010%20%2F%2011-C84435?style=flat-square&labelColor=272321" alt="Platform" />
    <img src="https://img.shields.io/badge/ARCHITECTURE-LOCAL--FIRST-272321?style=flat-square&labelColor=C84435" alt="Architecture" />
    <img src="https://img.shields.io/badge/PRICE-%240.00%20FREE%20FOREVER-F3E9D8?style=flat-square&labelColor=272321" alt="Price" />
  </p>
</div>

```text
+-----------------------------------------------------------------------------+
|  CODE & CHAOS // RELEASE TERMINAL                                           |
+-----------------------------------------------------------------------------+
|  PRODUCT       : Lumora Island (v1.0.0)                                     |
|  TAGLINE       : Every edge. Alive in real time.                            |
|  COLLECTIVE    : Three Developers (Independent Studio)                      |
|  TARGET        : Windows 10 (1803+) & Windows 11 (x64)                      |
|  DELIVERABLES  : LumoraIsland-Setup-1.0.0.exe / LumoraIsland-Portable-1.0.0.exe |
|  TELEMETRY     : Zero (Local-First Execution)                               |
+-----------------------------------------------------------------------------+
```

> [!IMPORTANT]
> Lumora Island runs completely on your machine with zero cloud accounts, zero telemetry SDKs, and zero background tracking. Optional network lookup modules ship disabled by default and never transmit diagnostic or usage data.

## Overview

Lumora Island turns the top display bezel beneath your camera or screen edge into a responsive hardware-accelerated status surface. Built natively in Rust on Win32, Direct2D, DirectWrite, and WinRT, the overlay stays lightweight while reacting instantaneously to media playback, audio spectrum activity, system volume, display brightness, Bluetooth battery telemetry, notifications, clipboard history, hardware sensors, and active timers.

> [!NOTE]
> Installation starts the floating notch immediately and registers a companion desktop Control Center for adjusting geometry, monitor anchoring, theme palettes, motion physics, and module behavior.

## Specifications

| Specification | Detail |
| :--- | :--- |
| **User Cost** | `$0.00` Free Forever (Zero Subscriptions, Zero Ads) |
| **Telemetry** | Zero SDKs, Zero Background Endpoints, Zero Tracking |
| **Architecture** | Local-First Native Win32 / Direct2D / WinRT Engine |
| **Maintainers** | Three Developers (`CODE & CHAOS`) |
| **Packaging** | Branded Setup Installer (`.exe`) & Standalone Portable (`.exe`) |
| **Distribution** | GitHub Releases, Portable Archive, Microsoft Store Ready (MSIX) |
| **License** | Code & Chaos Source-Available View-Only License |

## Key Capabilities

- **Adaptive Geometry & Anchoring**: Switch between Top-Edge Notch, Floating Pill, and Windows 11 silhouettes across 6 screen anchors with per-monitor DPI scaling and independent expanded offsets.
- **Media Control & Live Spectrum**: Integrates with Windows System Media Transport Controls for artwork, playback transport, scrubbing, multi-source switching, and real-time WASAPI loopback audio visualizers (`Bars`, `Orb`, `Plasma`, `LED`).
- **System HUDs & Hardware Telemetry**: Displays Volume, Mute, Brightness, Battery state, Bluetooth device battery, Caps/Num Lock state, Do Not Disturb status, Mic/Camera privacy indicators, Countdown Timers, Clipboard previews, and CPU/GPU/RAM/Disk/Network metrics.
- **Theme Studio & Material Depth**: Ships with **Lumora Obsidian** plus seven tuned palettes (`Lumora Graphite`, `Lumora Slate`, `Lumora Nord`, `Lumora Evergreen`, `Lumora Espresso`, `Lumora Cobalt Ice`, `Lumora Porcelain`), custom hex overrides, DWM blur/acrylic backdrop composition, and contour border modes.
- **Dual Windows Packaging**: Includes a custom-branded Setup Installer (with Desktop shortcut, Start Menu entry, and branded Uninstaller) alongside a zero-install Portable executable.

> [!TIP]
> Portable users can drop `lumora.portable` next to the executable to keep all settings strictly inside the application directory for USB drive usage.

## Build & Release Packaging

Lumora Island is built in native Rust (`Win32`, `Direct2D`, `DirectWrite`, `WinRT`) with workspace release optimizations (`opt-level = 3`, link-time optimization, single codegen unit, symbol stripping, and `panic = "abort"`).

```powershell
# Run core tests and produce versioned Setup Installer + Portable deliverables
.\scripts\package-windows.ps1
```

Packaged outputs in `releases/windows/`:
- `LumoraIsland-Setup-1.0.0.exe` (and `.sha256` checksum)
- `LumoraIsland-Portable-1.0.0.exe` (and `.sha256` checksum)
- `LumoraIsland-Portable-Bundle-1.0.0.zip`

Pushing a semantic version tag (`v*.*.*`) automatically triggers [.github/workflows/release.yml](.github/workflows/release.yml) to compile, package, checksum, and attach the release binaries to GitHub Releases.

## License

This repository is governed by the **CODE & CHAOS Source-Available View-Only License** (`LICENSE`). All rights reserved.
