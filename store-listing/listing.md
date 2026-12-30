# Microsoft Store Listing & Partner Center Guide - Lumora Island

Official Microsoft Store submission cheat sheet for **Lumora Island** by **CODE & CHAOS**.

---

## 1. Partner Center Identity & Identifiers (Exact Values)

| Field | Value |
| :--- | :--- |
| **Package/Identity/Name** | `CODECHAOS.LumoraIsland` |
| **Package/Identity/Publisher** | `CN=1DEED09E-DE2B-4E04-B950-82B3ED197305` |
| **Package/Properties/PublisherDisplayName** | `CODE & CHAOS` |
| **Package Family Name (PFN)** | `CODECHAOS.LumoraIsland_e5b51hmv4rzx2` |
| **Package SID** | `S-1-15-2-1933642222-1457060400-2135986890-2279481095-1065028199-690642664-2594889010` |
| **Store ID** | `9N9QK7WCFTPV` |
| **Store Web URL** | `https://apps.microsoft.com/detail/9N9QK7WCFTPV` |
| **Store Protocol Link** | `ms-windows-store://pdp/?productid=9N9QK7WCFTPV` |
| **MSA App Id** | `541653de-a411-42fb-ba49-684219ba3b66` |

---

## 2. Store Listing Copy (Ready to Paste)

### App Name
`Lumora Island`

### Short Description (127 / 150 chars max)
`Sculpted Liquid Glass dynamic top island for Windows with live media, focus timers, widgets, and quick workspace controls.`

### Full Description

```text
Lumora Island brings a sculpted Liquid Glass dynamic top island studio, workspace utility deck, and live desktop suite to Windows 10 and Windows 11. Built completely in native Rust (Win32, Direct2D, and DirectWrite) by CODE & CHAOS, it stays fast and lightweight while keeping every edge of your desktop interactive.

SCULPTED TOP NOTCH STUDIO (13 INTERACTIVE PAGES)
Switch smoothly across 13 dedicated pages right at the top of your screen using scroll gestures or capsule navigation:
- Home (Daily & Work Modes): Live media deck, 5-day calendar strip, quick tasks, hydration ring, and weather glance.
- Music & Audio: Animated vinyl record or dual-reel retro cassette deck with live scrubber and synced LRC lyrics.
- Focus Studio: Timer, Pomodoro, and Stopwatch modes with 12 preset durations synced directly with Control Center.
- Hydration Tracker: One-tap +200 ml / +500 ml daily water tracking toward your target.
- File Shelf & Clipboard Vault: Drag files to the top bezel, pin important clips, and filter history by links, colors, code, or text.
- LAN File Transfer: Share shelf files with mobile devices on your local Wi-Fi using a built-in QR code.
- Tasks, Calendar, Weather, Worship, Finance, System Controls & Pro Tools: Full offline task lists, manual calendar events or .ics feed support, city forecast bars, offline prayer sun arc, income/expense log, hardware toggles, mic mute, and system tray mirroring.

26 COMPANION FACES & PRIVACY DOTS
Choose from 26 built-in companion avatars or upload a custom circular portrait photo with a selectable confidence halo ring. When apps access your microphone or camera, Lumora displays bold red mic and green camera indicators at the edge of the notch.

AIRY LIQUID GLASS CONTROL CENTER
Configure every feature cleanly from a 2-segment Glass Control Center (Notch Studio + Appearance & Glass):
- 21 frosted dark and light Liquid Glass themes plus 10 bundled 4K wallpapers with automatic accent color extraction.
- Choose from Top-Edge Notch, Floating Pill, Windows 11 Card, or Ultra-Slim Line shapes across top or bottom anchors and any monitor.
- Toggle fullscreen auto-hide, per-window-maximize auto-slim, animations, FPS, and global shortcuts (Spotlight Alt+Space, Hide/Show Ctrl+Alt+D).

LOCAL-FIRST, PRIVATE & FREE FOREVER
- 100% free forever with zero ads, zero paywalls, and zero subscriptions.
- Zero dummy seed data: every note, finance entry, calendar event, and widget stays empty until you add it.
- Runs completely standalone offline with local JSON storage and encrypted Windows Credential Manager storage for optional API keys.
```

### What's New in This Version (`1.0.0.0`)

```text
- Initial Microsoft Store release of Lumora Island v1.0.0 by CODE & CHAOS.
- Clean 13-page Liquid Glass Dynamic Top Island with spring animations and Light/Dark polarity.
- Native Liquid Glass Control Center with full data entry controls for Finance, Water, Focus Pomodoro, Calendar, Weather, Worship Cities, File Shelf, and Pinned Websites.
- 26 Companion Faces, custom circular avatar cropper, bold Red Mic and Green Camera privacy indicators, and 116 cataloged widgets.
- Zero dummy seed data across all modules and clean Microsoft Store auto-update compliance.
```

### Key Product Features (7 single-line bullets, each under 200 chars)

1. `13-page Liquid Glass top notch with spring animations, media Vinyl/Cassette decks, Focus timers, Shelf, Clipboard, Weather, Finance, and System controls.`
2. `Native Windows Acrylic Control Center separating Notch Studio and Appearance & Glass with zero sidebar clutter.`
3. `21 Liquid Glass themes, Light and Dark glass polarity, 10 bundled 4K wallpapers, and automatic wallpaper accent extraction.`
4. `26 Companion Faces plus custom portrait photo upload with Halo ring and bold Red Mic / Green Camera live privacy indicators.`
5. `Pro Desktop Suite with Apps Launchpad, Spotlight search, Screen OCR, Color Picker, QR Studio, Voice Memo, and Window Tiling.`
6. `Zero dummy data and full in-app controls: add, edit, or clear every finance transaction, task, calendar event, site, and city locally.`
7. `Built in pure native Rust with Direct2D and DirectWrite for low idle memory usage, standalone offline operation, and $0.00 forever pricing.`

### Search Terms (7 keywords, each under 30 chars)

1. `Dynamic Island` (14 chars)
2. `Notch Utility` (13 chars)
3. `Desktop Widgets` (15 chars)
4. `Pomodoro Timer` (14 chars)
5. `Clipboard Manager` (17 chars)
6. `Liquid Glass` (12 chars)
7. `Window Tiling` (13 chars)

---

## 3. Properties, Age Rating & Legal Fields

| Field | Exact Value |
| :--- | :--- |
| **Category** | `Utilities & tools` |
| **Subcategory** | `System utilities` *(or `Personalization` if listed under Utilities)* |
| **Privacy Policy URL** | `https://codeandchaos.dpdns.org/privacy/lumora-island` |
| **Website** | `https://lumoraisland.codeandchaos.dpdns.org/` |
| **Support Contact / Email** | `codeandchaos.studio@gmail.com` |
| **Copyright** | `2026 CODE & CHAOS. All rights reserved.` |
| **Pricing & Availability** | Free (`$0.00`), All Markets |
| **Age Rating (IARC)** | `Ages 3+` (Utility software; no violence, no gambling, no social chat, optional user-entered text notes/links only) |
| **System Requirements (Minimum)** | Windows 10 version 1809 (Build `17763.0`) or higher, 64-bit (`x64`), 4 GB RAM recommended |

---

## 4. `runFullTrust` Justification & Notes for Certification

### Capability Declaration Justification (`runFullTrust`)
```text
Lumora Island is a native desktop system utility built with Win32, Direct2D, DirectWrite, and Rust that provides an always-available top-edge desktop bar, global hotkeys, drag-and-drop File Shelf, window layout tiling, hardware brightness/radio shortcuts, system tray app mirroring, and clipboard history. These Windows desktop integration features require standard Win32 APIs (CreateWindowExW, RegisterHotKey, EnumWindows, WM_CLIPBOARDUPDATE, OLE drag-and-drop, and Windows Credential Manager) exposed via the Windows.FullTrustApplication extension (runFullTrust).
```

### Notes for Certification (3-Step Offline Reviewer Walkthrough)
```text
Product Name: Lumora Island
Store Package Signed By: Microsoft Store Partner Center (unsigned MSIX submitted for Store signing)
Account / Login Requirement: None (zero login or sign-up required; works standalone offline)
Auto-Updater Behavior: External GitHub installer/updater checks are automatically disabled when running inside the MSIX Store package; updates are handled exclusively by Microsoft Store.

Offline Certification Walkthrough:
1. Launch "Lumora Island" from Start Menu. Both lumora-control.exe (Control Center) and lumora-overlay.exe (Top Notch Overlay) start immediately offline with zero sign-in prompts.
2. In Control Center, switch between "Notch Studio" tabs (such as Focus, Finance & World) to configure data locally, or switch themes under "Appearance & Glass" to preview live styling updates on the top floating island.
3. Click or hover the top-center floating pill to expand the 13-page Notch overlay and test interactive local widgets (Home, Music controls, Focus Timer presets, Water tracker, Clipboard/Shelf, and System Quick Controls). Right-click the tray icon or click "x" in Control Center to exit cleanly.
```

---

## 5. Step-by-Step Guide: How to Submit & Update on Microsoft Partner Center

### First-Time Submission Checklist
1. **Build the unsigned `.msix` & Store PNG assets** (or download `LumoraIsland-Store-X.Y.Z.msix` from the GitHub Release):
   - Local test build: `powershell -ExecutionPolicy Bypass -File .\scripts\package-msix.ps1`
   - Render Store screenshots & logo: `node .\store-listing\render-assets.mjs`
2. Open **Microsoft Partner Center -> Apps and games -> Lumora Island -> Start your submission**.
3. **Pricing and availability**: Set Price = **Free**, Markets = **All**, Visibility = **Public**.
4. **Properties**: Category = **Utilities & tools**, Privacy Policy URL = `https://codeandchaos.dpdns.org/privacy/lumora-island`, Support Email = `codeandchaos.studio@gmail.com`, Website = `https://lumoraisland.codeandchaos.dpdns.org/`.
5. **Age ratings**: Complete the quick IARC questionnaire (utility tool, all "No" answers -> `3+` / Everyone).
6. **Packages**: Upload `releases/windows/LumoraIsland-Store-1.0.0.msix` (`x64`). Verify Partner Center validates `Identity/Name = CODECHAOS.LumoraIsland`, `PublisherDisplayName = CODE & CHAOS`, and `Version = 1.0.0.0`.
7. **Store listings -> English (United States)**:
   - Paste Title, Short Description, Full Description, What's New, Key Features, and Search Terms from Section 2 above.
   - Upload `store-listing/assets/store-logo-300x300.png` as App Tile Icon (`300x300`).
   - Upload `store-listing/assets/hero-banner-1920x1080.png` as Store Promotional Artwork / Poster (`1920x1080`).
   - Upload `01-hero-reveal-1920x1080.png` through `05-local-first-specs-1920x1080.png` as Desktop Screenshots (`1920x1080`).
8. **Submission options**: Paste the `runFullTrust` justification and 3-step offline walkthrough into **Notes for certification**, then click **Submit to the Store**.

### Future Version Updates (After Running `.\release`)
1. Run `.\release patch` (or `minor` / `major`). GitHub Actions automatically builds `LumoraIsland-Store-<version>.msix` with `<Version>` bumped to `<Major>.<Minor>.<Patch>.0` and attaches it to the GitHub Release.
2. Download `LumoraIsland-Store-<version>.msix` from the GitHub Release (or use the local `releases/windows/LumoraIsland-Store-<version>.msix`).
3. Open **Partner Center -> Lumora Island -> Update**.
4. Under **Packages**, delete the old `.msix` and upload the new `LumoraIsland-Store-<version>.msix`.
5. Under **Store listings -> English**, update **What's new in this version**, then click **Submit to the Store**.
