#!/usr/bin/env node
import { createServer } from "node:http";
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");
const outDir = path.join(__dirname, "assets");
fs.mkdirSync(outDir, { recursive: true });

function readVersion() {
  const toml = fs.readFileSync(path.join(repoRoot, "Cargo.toml"), "utf8");
  const m = toml.match(/^version\s*=\s*"([^"]+)"/m);
  return m ? m[1] : "1.0.0";
}

function findBrowser() {
  const candidates = [
    process.env.LUMORA_BROWSER,
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  ].filter(Boolean);
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  throw new Error("Could not find Chrome or Microsoft Edge for offline asset rendering.");
}

const APP_VERSION = readVersion();

const SHARED_CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  :root {
    --obsidian: #03050C;
    --bg: #05070B;
    --surface: #0B101B;
    --surface-glass: rgba(11, 16, 27, 0.78);
    --border: rgba(56, 217, 255, 0.22);
    --border-soft: rgba(241, 246, 255, 0.12);
    --cobalt: #1D63FF;
    --cyan: #38D9FF;
    --ice: #F1F6FF;
    --steel: #92AAD0;
    --emerald: #30D158;
    --red: #EF4444;
  }
  html, body {
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--obsidian);
    color: var(--ice);
    font-family: "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif;
    -webkit-font-smoothing: antialiased;
  }
  .stage {
    position: relative;
    width: 1920px;
    height: 1080px;
    overflow: hidden;
    background:
      radial-gradient(1100px 620px at 78% 18%, rgba(29, 99, 255, 0.22), transparent 65%),
      radial-gradient(880px 560px at 18% 72%, rgba(56, 217, 255, 0.13), transparent 65%),
      linear-gradient(160deg, #03050C 0%, #05070B 52%, #070C17 100%);
  }
  .wall-tint {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.16;
    filter: blur(22px) saturate(1.15);
    transform: scale(1.06);
  }
  .grid-overlay {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(241, 246, 255, 0.028) 1px, transparent 1px),
      linear-gradient(90deg, rgba(241, 246, 255, 0.028) 1px, transparent 1px);
    background-size: 64px 64px;
    mask-image: linear-gradient(180deg, rgba(0,0,0,0.8) 0%, rgba(0,0,0,0.12) 100%);
  }
  .safe-frame {
    position: relative;
    z-index: 2;
    width: 1920px;
    height: 710px;
    padding: 44px 88px 18px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .eyebrow-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .brand-pill {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    padding: 8px 18px 8px 10px;
    border-radius: 999px;
    background: rgba(11, 16, 27, 0.86);
    border: 1px solid rgba(56, 217, 255, 0.28);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 0.04em;
    color: var(--ice);
  }
  .brand-pill img {
    width: 28px;
    height: 28px;
    border-radius: 8px;
  }
  .meta-tag {
    padding: 8px 18px;
    border-radius: 999px;
    background: rgba(29, 99, 255, 0.16);
    border: 1px solid rgba(56, 217, 255, 0.35);
    color: var(--cyan);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .two-col {
    display: grid;
    grid-template-columns: 590px 1fr;
    gap: 54px;
    align-items: center;
    height: 468px;
  }
  .headline {
    font-size: 54px;
    line-height: 1.07;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--ice);
    margin-bottom: 18px;
  }
  .headline .accent {
    background: linear-gradient(90deg, #38D9FF 0%, #60A5FA 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
  }
  .subcopy {
    font-size: 21px;
    line-height: 1.48;
    color: var(--steel);
    margin-bottom: 26px;
  }
  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .chip {
    padding: 9px 16px;
    border-radius: 999px;
    background: rgba(241, 246, 255, 0.06);
    border: 1px solid rgba(241, 246, 255, 0.14);
    font-size: 14px;
    font-weight: 600;
    color: var(--ice);
  }
  .chip.active {
    background: rgba(56, 217, 255, 0.16);
    border-color: rgba(56, 217, 255, 0.45);
    color: var(--cyan);
  }
  .glass-panel {
    position: relative;
    border-radius: 24px;
    background: linear-gradient(155deg, rgba(16, 24, 42, 0.90) 0%, rgba(5, 7, 11, 0.94) 100%);
    border: 1px solid rgba(56, 217, 255, 0.28);
    box-shadow:
      0 28px 80px rgba(0, 0, 0, 0.65),
      inset 0 1px 0 rgba(255, 255, 255, 0.18);
    padding: 26px;
  }
  .notch-pill {
    margin: 0 auto 22px;
    width: 390px;
    height: 46px;
    border-radius: 999px;
    background: #03050C;
    border: 1.5px solid rgba(56, 217, 255, 0.48);
    box-shadow: 0 12px 32px rgba(29, 99, 255, 0.26);
    padding: 0 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 14px;
    font-weight: 600;
  }
  .avatar-dot {
    width: 28px;
    height: 28px;
    border-radius: 999px;
    border: 2px solid var(--cyan);
    object-fit: cover;
  }
  .privacy-dots {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .dot-red { width: 9px; height: 9px; border-radius: 50%; background: #EF4444; box-shadow: 0 0 10px #EF4444; }
  .dot-green { width: 9px; height: 9px; border-radius: 50%; background: #22C55E; box-shadow: 0 0 10px #22C55E; }
  .subtile {
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 16px;
    padding: 16px 18px;
  }
  .bottom-ambient {
    position: relative;
    width: 100%;
    height: 94px;
    z-index: 2;
    border-radius: 20px;
    border: 1px solid rgba(56, 217, 255, 0.22);
    background: linear-gradient(180deg, rgba(11, 16, 27, 0.84) 0%, rgba(5, 7, 11, 0.92) 100%);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 32px;
  }
  .lower-ambient-stage {
    position: absolute;
    left: 88px;
    right: 88px;
    top: 742px;
    bottom: 0;
    border-radius: 28px 28px 0 0;
    border-top: 1px solid rgba(56, 217, 255, 0.14);
    border-left: 1px solid rgba(56, 217, 255, 0.10);
    border-right: 1px solid rgba(56, 217, 255, 0.10);
    background: radial-gradient(700px 260px at 50% 0%, rgba(29, 99, 255, 0.18), rgba(5, 7, 11, 0.45) 70%);
    pointer-events: none;
  }
`;

function wrapPage(innerHtml) {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<style>${SHARED_CSS}</style>
</head>
<body>${innerHtml}</body>
</html>`;
}

function renderStoreLogo() {
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    width: 300px;
    height: 300px;
    overflow: hidden;
    background: radial-gradient(circle at 50% 35%, #11224A 0%, #05070B 68%, #03050C 100%);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .frame {
    position: relative;
    width: 260px;
    height: 260px;
    border-radius: 58px;
    background: #03050C;
    border: 2.5px solid rgba(56, 217, 255, 0.48);
    box-shadow: 0 18px 46px rgba(0, 0, 0, 0.75), inset 0 1px 0 rgba(255, 255, 255, 0.22);
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transform: scale(1.04);
  }
</style>
</head>
<body>
  <div class="frame">
    <img src="/assets/brand/lumora-icon-512.png" alt="Lumora Island" />
  </div>
</body>
</html>`;
}

function renderHeroBanner() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-aurora.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame" style="height: 1080px; justify-content: center; padding: 80px 110px;">
      <div style="display:grid; grid-template-columns: 740px 1fr; gap: 64px; align-items: center;">
        <div>
          <div class="brand-pill" style="margin-bottom: 28px;">
            <img src="/assets/brand/lumora-icon-512.png" alt="" />
            <span>CODE &amp; CHAOS  |  v${APP_VERSION}</span>
          </div>
          <h1 class="headline" style="font-size: 74px; margin-bottom: 22px;">
            LUMORA <span class="accent">ISLAND</span>
          </h1>
          <p class="subcopy" style="font-size: 26px; margin-bottom: 34px;">
            Liquid Glass dynamic top island, 13 interactive notch pages, 26 companion faces, and 116 live widgets built natively for Windows 10 and Windows 11.
          </p>
          <div class="chip-row">
            <span class="chip active">Pure Native Rust + Direct2D</span>
            <span class="chip">Windows 11 Acrylic Glass</span>
            <span class="chip">Zero Telemetry</span>
            <span class="chip">Free Forever ($0.00)</span>
          </div>
        </div>
        <div class="glass-panel" style="padding: 34px;">
          <div class="notch-pill" style="width: 440px; height: 54px;">
            <div style="display:flex; align-items:center; gap:10px;">
              <img class="avatar-dot" src="/avatars/boy_01.png" alt="" />
              <span>Lumora Studio</span>
            </div>
            <div class="privacy-dots">
              <span class="dot-red"></span>
              <span class="dot-green"></span>
              <span style="margin-left:8px; color:#92AAD0;">10:30 AM</span>
            </div>
          </div>
          <div style="display:grid; grid-template-columns: 1fr 1fr; gap: 16px; margin-bottom: 16px;">
            <div class="subtile">
              <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase; margin-bottom:8px;">Top Notch Pages</div>
              <div style="font-size:28px; font-weight:700;">13 Interactive Views</div>
              <div style="font-size:14px; color:#92AAD0; margin-top:6px;">Home, Music, Focus, Water, Shelf, LAN Beam, Tasks, Calendar, Weather, Prayer, Finance</div>
            </div>
            <div class="subtile">
              <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase; margin-bottom:8px;">Glass Polarity</div>
              <div style="font-size:28px; font-weight:700;">21 Studio Themes</div>
              <div style="font-size:14px; color:#92AAD0; margin-top:6px;">Midnight Obsidian, Porcelain Light, Acrylic Frost &amp; 10 4K Wallpapers</div>
            </div>
          </div>
          <div class="subtile" style="display:flex; justify-content:space-between; align-items:center;">
            <div>
              <div style="font-size:16px; font-weight:600;">Control Center &amp; Apps Launchpad</div>
              <div style="font-size:13px; color:#92AAD0; margin-top:3px;">Every notch module operates directly from clean Win32 Direct2D controls</div>
            </div>
            <div style="padding:10px 20px; border-radius:12px; background:#1D63FF; font-size:14px; font-weight:700;">Windows 10 / 11 x64</div>
          </div>
        </div>
      </div>
    </div>
  </div>`);
}

function slide01HeroReveal() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-aurora.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame">
      <div class="eyebrow-row">
        <div class="brand-pill">
          <img src="/assets/brand/lumora-icon-512.png" alt="" />
          <span>LUMORA ISLAND  v${APP_VERSION}</span>
        </div>
        <span class="meta-tag">01 / Dynamic Top Island Studio</span>
      </div>

      <div class="two-col">
        <div>
          <h1 class="headline">Every Edge. <span class="accent">Alive in Real Time.</span></h1>
          <p class="subcopy">
            Sculpted Liquid Glass top-edge notch engineered natively in Rust and Direct2D. Unobtrusive when idle, fluid when expanded.
          </p>
          <div class="chip-row">
            <span class="chip active">4 Island Silhouettes</span>
            <span class="chip">Spring Physics</span>
            <span class="chip">Fullscreen Auto-Hide</span>
          </div>
        </div>

        <div class="glass-panel">
          <div class="notch-pill" style="width: 460px;">
            <div style="display:flex; align-items:center; gap:10px;">
              <img class="avatar-dot" src="/avatars/girl_08.png" alt="" />
              <span>Lumora</span>
            </div>
            <div style="display:flex; align-items:center; gap:10px;">
              <span style="width:8px; height:8px; border-radius:50%; background:#30D158;"></span>
              <span style="color:#92AAD0;">Sat 19 Dec</span>
              <span>5:30 PM</span>
            </div>
          </div>

          <div style="background:rgba(3,5,12,0.92); border:1px solid rgba(255,255,255,0.12); border-radius:22px; padding:22px;">
            <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:16px;">
              <span style="font-size:15px; font-weight:700;">Home  |  Daily &amp; Work Deck</span>
              <span style="font-size:12px; color:#38D9FF; border:1px solid rgba(56,217,255,0.35); padding:4px 12px; border-radius:999px;">Ask  |  Control Center</span>
            </div>
            <div style="display:grid; grid-template-columns: 1.25fr 1fr 0.85fr 0.9fr; gap:12px;">
              <div class="subtile">
                <div style="width:42px; height:42px; border-radius:10px; background:linear-gradient(135deg,#1D63FF,#38D9FF); margin-bottom:10px;"></div>
                <div style="font-size:14px; font-weight:700;">Media Session</div>
                <div style="font-size:12px; color:#92AAD0; margin-top:4px;">Vinyl &amp; Cassette Decks</div>
                <div style="display:flex; gap:6px; margin-top:12px;">
                  <span style="padding:4px 10px; border-radius:999px; background:#1D63FF; font-size:11px; font-weight:700;">Daily</span>
                  <span style="padding:4px 10px; border-radius:999px; background:rgba(255,255,255,0.08); font-size:11px;">Work</span>
                </div>
              </div>
              <div class="subtile">
                <div style="display:flex; justify-content:space-between; font-size:12px; margin-bottom:12px;">
                  <span style="color:#92AAD0;">17</span><span style="color:#92AAD0;">18</span>
                  <span style="background:#1D63FF; padding:2px 8px; border-radius:6px; font-weight:700;">19</span>
                  <span style="color:#92AAD0;">20</span><span style="color:#92AAD0;">21</span>
                </div>
                <div style="font-size:13px; font-weight:600;">Calendar Strip</div>
                <div style="font-size:12px; color:#92AAD0; margin-top:4px;">Local &amp; .ics Feed</div>
              </div>
              <div class="subtile">
                <div style="font-size:11px; color:#92AAD0; margin-bottom:8px;">Weather</div>
                <div style="width:26px; height:26px; border-radius:50%; background:#FACC15; margin-bottom:8px;"></div>
                <div style="font-size:13px; font-weight:700;">Local Forecast</div>
              </div>
              <div class="subtile">
                <div style="font-size:11px; color:#92AAD0; margin-bottom:8px;">Hydration</div>
                <div style="font-size:22px; font-weight:700; color:#38D9FF;">Goal</div>
                <div style="margin-top:12px; text-align:center; padding:5px 0; border-radius:999px; background:#1D63FF; font-size:12px; font-weight:700;">+200 ml</div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div class="bottom-ambient">
        <div>
          <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;">Four Anchor Shapes</div>
          <div style="font-size:20px; font-weight:700; margin-top:3px;">Top-Edge Notch  |  Floating Pill  |  Windows 11 Card  |  Ultra-Slim Line</div>
        </div>
        <div style="font-size:14px; color:#92AAD0;">Primary Display, Multi-Monitor &amp; Follow Cursor Modes</div>
      </div>
    </div>
    <div class="lower-ambient-stage"></div>
  </div>`);
}

function slide02SignatureFeature() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-peaks.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame">
      <div class="eyebrow-row">
        <div class="brand-pill">
          <img src="/assets/brand/lumora-icon-512.png" alt="" />
          <span>13-PAGE NOTCH STUDIO</span>
        </div>
        <span class="meta-tag">02 / Workspace &amp; Conferencing</span>
      </div>

      <div class="two-col">
        <div>
          <h1 class="headline">Music, Focus &amp; <span class="accent">Live Privacy Dots.</span></h1>
          <p class="subcopy">
            Spinning Vinyl and Retro Cassette players, Focus Pomodoro timers, File Shelf drag-and-drop, Clipboard filters, and real-time Red Mic + Green Camera indicators.
          </p>
          <div class="chip-row">
            <span class="chip active">Red Mic Dot</span>
            <span class="chip active">Green Camera Dot</span>
            <span class="chip">Clipboard Filters</span>
            <span class="chip">LAN QR Transfer</span>
          </div>
        </div>

        <div class="glass-panel">
          <div style="display:grid; grid-template-columns: 1fr 1fr; gap:16px;">
            <div class="subtile">
              <div style="display:flex; align-items:center; justify-content:space-between; margin-bottom:10px;">
                <span style="font-size:14px; font-weight:700;">Retro Cassette &amp; Vinyl</span>
                <span style="font-size:11px; color:#38D9FF;">Synced Lyrics</span>
              </div>
              <div style="height:82px; border-radius:12px; background:linear-gradient(135deg,#091224,#122140); border:1px solid rgba(56,217,255,0.28); display:flex; align-items:center; justify-content:space-around; padding:0 18px;">
                <div style="width:40px; height:40px; border-radius:50%; border:4px solid #38D9FF; background:#03050C;"></div>
                <div style="height:6px; flex:1; margin:0 14px; border-radius:99px; background:rgba(255,255,255,0.14); overflow:hidden;">
                  <div style="width:62%; height:100%; background:#38D9FF;"></div>
                </div>
                <div style="width:40px; height:40px; border-radius:50%; border:4px solid #1D63FF; background:#03050C;"></div>
              </div>
            </div>

            <div class="subtile">
              <div style="display:flex; align-items:center; justify-content:space-between; margin-bottom:10px;">
                <span style="font-size:14px; font-weight:700;">Conferencing Indicators</span>
                <div class="privacy-dots"><span class="dot-red"></span><span class="dot-green"></span></div>
              </div>
              <div style="font-size:13px; color:#92AAD0; line-height:1.5;">
                Instant visual alerts whenever a desktop app opens your microphone or webcam, plus one-click global Mic Mute in System Controls.
              </div>
            </div>

            <div class="subtile">
              <div style="font-size:14px; font-weight:700; margin-bottom:8px;">Focus &amp; Pomodoro Studio</div>
              <div style="display:flex; gap:8px; flex-wrap:wrap;">
                <span class="chip active">25 min Focus</span>
                <span class="chip">5 min Break</span>
                <span class="chip">Stopwatch</span>
              </div>
            </div>

            <div class="subtile">
              <div style="font-size:14px; font-weight:700; margin-bottom:8px;">Clipboard &amp; Drag Shelf</div>
              <div style="display:flex; gap:8px; flex-wrap:wrap;">
                <span class="chip">Pin Clips</span>
                <span class="chip">Links / Code</span>
                <span class="chip">LAN QR Drop</span>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div class="bottom-ambient">
        <div>
          <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;">Pro Desktop Suite</div>
          <div style="font-size:20px; font-weight:700; margin-top:3px;">Spotlight (Alt+Space)  |  Screen OCR (Ctrl+Alt+T)  |  Color Picker  |  Window Tiling</div>
        </div>
        <div style="font-size:14px; color:#92AAD0;">15 Global Keyboard Shortcuts</div>
      </div>
    </div>
    <div class="lower-ambient-stage"></div>
  </div>`);
}

function slide03WorkflowControls() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-skyline.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame">
      <div class="eyebrow-row">
        <div class="brand-pill">
          <img src="/assets/brand/lumora-icon-512.png" alt="" />
          <span>LIQUID GLASS CONTROL CENTER</span>
        </div>
        <span class="meta-tag">03 / Interface-Driven Workflow</span>
      </div>

      <div class="two-col">
        <div>
          <h1 class="headline">Clean <span class="accent">Two-Segment</span> Control Studio.</h1>
          <p class="subcopy">
            No cluttered sidebars. Operate every notch page, start Focus timers, track hydration, add finance entries, pin websites, and mirror tray apps from one translucent Acrylic window.
          </p>
          <div class="chip-row">
            <span class="chip active">Notch Studio</span>
            <span class="chip active">Appearance &amp; Glass</span>
            <span class="chip">Live Cross-Process Sync</span>
          </div>
        </div>

        <div class="glass-panel">
          <div style="display:flex; align-items:center; justify-content:space-between; margin-bottom:18px; padding-bottom:14px; border-bottom:1px solid rgba(255,255,255,0.10);">
            <div style="display:flex; align-items:center; gap:10px;">
              <img src="/assets/brand/lumora-icon-512.png" style="width:26px; height:26px;" alt="" />
              <span style="font-weight:700;">Lumora Control Center</span>
            </div>
            <div style="display:flex; background:rgba(255,255,255,0.06); border-radius:999px; padding:4px;">
              <span style="padding:6px 18px; border-radius:999px; background:#F1F6FF; color:#03050C; font-size:12px; font-weight:700;">Notch Studio</span>
              <span style="padding:6px 18px; font-size:12px; color:#92AAD0; font-weight:600;">Appearance &amp; Glass</span>
            </div>
          </div>

          <div style="display:grid; grid-template-columns: 1fr 1fr; gap:14px;">
            <div class="subtile">
              <div style="font-size:13px; font-weight:700; margin-bottom:8px;">Focus &amp; Hydration Sync</div>
              <div style="display:flex; gap:8px; margin-bottom:8px;">
                <span style="padding:6px 12px; border-radius:8px; background:#1D63FF; font-size:12px; font-weight:700;">Start Focus</span>
                <span style="padding:6px 12px; border-radius:8px; background:rgba(255,255,255,0.08); font-size:12px;">+200 ml</span>
                <span style="padding:6px 12px; border-radius:8px; background:rgba(255,255,255,0.08); font-size:12px;">+500 ml</span>
              </div>
              <div style="font-size:12px; color:#92AAD0;">Work 15/25/45/60m &amp; Daily Target</div>
            </div>

            <div class="subtile">
              <div style="font-size:13px; font-weight:700; margin-bottom:8px;">Finance &amp; World Cities</div>
              <div style="font-size:12px; color:#92AAD0; line-height:1.5;">
                Custom currency ($ € £ ₹ ¥), monthly budget, income/expense entry form, live Open-Meteo city weather, and offline Worship schedules.
              </div>
            </div>

            <div class="subtile">
              <div style="font-size:13px; font-weight:700; margin-bottom:8px;">Manual Calendar &amp; .ics</div>
              <div style="font-size:12px; color:#92AAD0;">Add events locally or sync read-only .ics calendar feeds.</div>
            </div>

            <div class="subtile">
              <div style="font-size:13px; font-weight:700; margin-bottom:8px;">Quick Actions &amp; Tray Mirror</div>
              <div style="font-size:12px; color:#92AAD0;">Launch Task Manager, Snip, Lock, and pinned websites right from the notch.</div>
            </div>
          </div>
        </div>
      </div>
      <div class="bottom-ambient">
        <div>
          <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;">Zero Dummy Data Policy</div>
          <div style="font-size:20px; font-weight:700; margin-top:3px;">Starts 100% Empty ($0.00 / 0 ml / No Seed Rows) Until You Add Your Own Data</div>
        </div>
        <div style="font-size:14px; color:#92AAD0;">Instant Local JSON Persistence</div>
      </div>
    </div>
    <div class="lower-ambient-stage"></div>
  </div>`);
}

function slide04CustomizationThemes() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-aurora.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame">
      <div class="eyebrow-row">
        <div class="brand-pill">
          <img src="/assets/brand/lumora-icon-512.png" alt="" />
          <span>21 THEMES &amp; 26 COMPANION FACES</span>
        </div>
        <span class="meta-tag">04 / Personalization &amp; Glass Material</span>
      </div>

      <div class="two-col">
        <div>
          <h1 class="headline"><span class="accent">21 Glass Themes</span> &amp; 26 Companion Faces.</h1>
          <p class="subcopy">
            Switch between Midnight Obsidian and Porcelain Daylight glass, pick from 10 bundled 4K wallpapers with automatic accent extraction, and personalize your circular portrait avatar.
          </p>
          <div class="chip-row">
            <span class="chip active">Light &amp; Dark Polarity</span>
            <span class="chip">10 4K Wallpapers</span>
            <span class="chip">6 Desktop Profiles</span>
          </div>
        </div>

        <div class="glass-panel">
          <div style="margin-bottom:16px;">
            <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase; margin-bottom:10px;">Companion Faces &amp; Custom Upload</div>
            <div style="display:grid; grid-template-columns: repeat(6, 1fr); gap:10px;">
              ${["boy_01.png","girl_02.png","boy_03.png","girl_04.png","boy_06.png","girl_08.png"].map((f, idx) => `
              <div style="background:rgba(255,255,255,0.05); border:1px solid ${idx===0 ? "#38D9FF" : "rgba(255,255,255,0.12)"}; border-radius:14px; padding:10px; text-align:center;">
                <img src="/avatars/${f}" style="width:52px; height:52px; border-radius:50%; border:2px solid ${idx===0 ? "#38D9FF" : "#1D63FF"};" alt="" />
              </div>`).join("")}
            </div>
          </div>

          <div style="display:grid; grid-template-columns: repeat(3, 1fr); gap:12px;">
            ${[
              ["Midnight Glass", "#03050C", "#38D9FF", "#F1F6FF"],
              ["Acrylic Reflection", "#0D131F", "#60A5FA", "#F1F5F9"],
              ["Sakura Daylight", "#FDF2F8", "#EC4899", "#1E1B2E"],
            ].map(([name, bg, acc, fg]) => `
            <div style="background:${bg}; color:${fg}; border:1px solid ${acc}; border-radius:14px; padding:14px;">
              <div style="display:flex; align-items:center; gap:8px; margin-bottom:6px;">
                <span style="width:12px; height:12px; border-radius:50%; background:${acc};"></span>
                <span style="font-size:13px; font-weight:700;">${name}</span>
              </div>
              <div style="font-size:11px; opacity:0.75;">Specular rim + refraction</div>
            </div>`).join("")}
          </div>
        </div>
      </div>
      <div class="bottom-ambient">
        <div>
          <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;">116 Built-In Widgets Across 12 Categories</div>
          <div style="font-size:20px; font-weight:700; margin-top:3px;">System, Productivity, Conferencing, Finance, Media, Weather &amp; Workspace Profiles</div>
        </div>
        <div style="font-size:14px; color:#92AAD0;">Auto-Sunset Light/Dark Switching</div>
      </div>
    </div>
    <div class="lower-ambient-stage"></div>
  </div>`);
}

function slide05LocalFirstSpecs() {
  return wrapPage(`
  <div class="stage">
    <img class="wall-tint" src="/assets/wallpapers/wall-emerald.jpg" alt="" />
    <div class="grid-overlay"></div>
    <div class="safe-frame">
      <div class="eyebrow-row">
        <div class="brand-pill">
          <img src="/assets/brand/lumora-icon-512.png" alt="" />
          <span>CODE &amp; CHAOS  |  ARCHITECTURE</span>
        </div>
        <span class="meta-tag">05 / Native Rust &amp; Local-First Privacy</span>
      </div>

      <div class="two-col">
        <div>
          <h1 class="headline">Pure Native Rust. <span class="accent">Local-First Privacy.</span></h1>
          <p class="subcopy">
            Zero telemetry, zero mandatory account sign-in, and zero background browser engine bloat. Built directly on Win32, Direct2D, and DirectWrite for responsive Windows performance.
          </p>
          <div class="chip-row">
            <span class="chip active">No Login Required</span>
            <span class="chip">Windows Credential Vault</span>
            <span class="chip">100% Free Forever</span>
          </div>
        </div>

        <div class="glass-panel">
          <div style="display:grid; grid-template-columns: 1fr 1fr; gap:14px;">
            <div class="subtile">
              <div style="font-size:12px; color:#38D9FF; font-weight:700; text-transform:uppercase;">Graphics Stack</div>
              <div style="font-size:22px; font-weight:700; margin-top:6px;">Win32 + Direct2D</div>
              <div style="font-size:13px; color:#92AAD0; margin-top:4px;">Zero heavy Chromium WebView background processes</div>
            </div>
            <div class="subtile">
              <div style="font-size:12px; color:#38D9FF; font-weight:700; text-transform:uppercase;">Data Ownership</div>
              <div style="font-size:22px; font-weight:700; margin-top:6px;">100% On Your PC</div>
              <div style="font-size:13px; color:#92AAD0; margin-top:4px;">Atomic JSON storage with automatic .bak recovery</div>
            </div>
            <div class="subtile">
              <div style="font-size:12px; color:#38D9FF; font-weight:700; text-transform:uppercase;">Platform Support</div>
              <div style="font-size:22px; font-weight:700; margin-top:6px;">Windows 10 &amp; 11</div>
              <div style="font-size:13px; color:#92AAD0; margin-top:4px;">Build 17763.0+ (x64) with DPI scaling support</div>
            </div>
            <div class="subtile">
              <div style="font-size:12px; color:#38D9FF; font-weight:700; text-transform:uppercase;">Security &amp; Cost</div>
              <div style="font-size:22px; font-weight:700; margin-top:6px;">$0.00 Forever</div>
              <div style="font-size:13px; color:#92AAD0; margin-top:4px;">No ads, no subscriptions, encrypted token vault</div>
            </div>
          </div>
        </div>
      </div>
      <div class="bottom-ambient">
        <div>
          <div style="font-size:13px; color:#38D9FF; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;">Publisher &amp; Support</div>
          <div style="font-size:20px; font-weight:700; margin-top:3px;">CODE &amp; CHAOS  |  https://lumoraisland.codeandchaos.dpdns.org/</div>
        </div>
        <div style="font-size:14px; color:#92AAD0;">Privacy: codeandchaos.dpdns.org/privacy/lumora-island</div>
      </div>
    </div>
    <div class="lower-ambient-stage"></div>
  </div>`);
}

const SLIDES = [
  { name: "store-logo-300x300.png", width: 300, height: 300, html: renderStoreLogo() },
  { name: "hero-banner-1920x1080.png", width: 1920, height: 1080, html: renderHeroBanner() },
  { name: "01-hero-reveal-1920x1080.png", width: 1920, height: 1080, html: slide01HeroReveal() },
  { name: "02-signature-feature-1920x1080.png", width: 1920, height: 1080, html: slide02SignatureFeature() },
  { name: "03-workflow-controls-1920x1080.png", width: 1920, height: 1080, html: slide03WorkflowControls() },
  { name: "04-customization-themes-1920x1080.png", width: 1920, height: 1080, html: slide04CustomizationThemes() },
  { name: "05-local-first-specs-1920x1080.png", width: 1920, height: 1080, html: slide05LocalFirstSpecs() },
];

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.nextId = 1;
    this.pending = new Map();
    this.events = [];
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener("open", resolve);
      this.ws.addEventListener("error", reject);
    });
    this.ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      } else if (msg.method) {
        for (const h of this.events) h(msg.method, msg.params);
      }
    });
  }
  async send(method, params = {}) {
    await this.ready;
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  waitFor(methodName, timeoutMs = 15000) {
    return new Promise((resolve, reject) => {
      const t = setTimeout(() => reject(new Error(`Timeout waiting for ${methodName}`)), timeoutMs);
      const handler = (m, p) => {
        if (m === methodName) {
          clearTimeout(t);
          this.events = this.events.filter((x) => x !== handler);
          resolve(p);
        }
      };
      this.events.push(handler);
    });
  }
  close() {
    this.ws.close();
  }
}

async function main() {
  const browserExe = findBrowser();
  const routes = new Map(SLIDES.map((s) => [`/${s.name}`, s.html]));

  const server = createServer((req, res) => {
    const reqPath = (req.url || "/").split("?")[0];
    if (routes.has(reqPath)) {
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(routes.get(reqPath));
      return;
    }
    let fsPath = null;
    if (reqPath.startsWith("/assets/")) {
      fsPath = path.join(repoRoot, reqPath.slice(1));
    } else if (reqPath.startsWith("/avatars/")) {
      fsPath = path.join(repoRoot, "crates", "lumora-core", "assets", "avatars", reqPath.slice("/avatars/".length));
    }
    if (fsPath && fs.existsSync(fsPath)) {
      const ext = path.extname(fsPath).toLowerCase();
      const mime = ext === ".png" ? "image/png" : ext === ".jpg" ? "image/jpeg" : "application/octet-stream";
      res.writeHead(200, { "Content-Type": mime });
      fs.createReadStream(fsPath).pipe(res);
      return;
    }
    res.writeHead(404);
    res.end("Not found");
  });

  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const port = server.address().port;
  const userDataDir = fs.mkdtempSync(path.join(repoRoot, "dist", "store-cdp-"));

  const proc = spawn(
    browserExe,
    [
      "--headless=new",
      "--disable-gpu",
      "--no-sandbox",
      "--remote-debugging-port=0",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"] }
  );

  try {
    const wsEndpoint = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Timed out waiting for CDP DevTools URL")), 15000);
      const onChunk = (chunk) => {
        const text = chunk.toString("utf8");
        const m = text.match(/DevTools listening on (ws:\/\/[^\s]+)/);
        if (m) {
          clearTimeout(timer);
          resolve(m[1]);
        }
      };
      proc.stderr.on("data", onChunk);
      proc.stdout.on("data", onChunk);
    });

    const pagesRes = await fetch(wsEndpoint.replace(/^ws:/, "http:").replace(/\/devtools\/browser\/.*/, "/json/list"));
    const pages = await pagesRes.json();
    const target = pages.find((p) => p.type === "page") || pages[0];
    const cdp = new CdpClient(target.webSocketDebuggerUrl);

    await cdp.send("Page.enable");
    for (const slide of SLIDES) {
      await cdp.send("Emulation.setDeviceMetricsOverride", {
        width: slide.width,
        height: slide.height,
        deviceScaleFactor: 1,
        mobile: false,
      });
      const loaded = cdp.waitFor("Page.loadEventFired");
      await cdp.send("Page.navigate", { url: `http://127.0.0.1:${port}/${slide.name}` });
      await loaded;
      await new Promise((r) => setTimeout(r, 150));
      const shot = await cdp.send("Page.captureScreenshot", {
        format: "png",
        clip: { x: 0, y: 0, width: slide.width, height: slide.height, scale: 1 },
      });
      const outFile = path.join(outDir, slide.name);
      fs.writeFileSync(outFile, Buffer.from(shot.data, "base64"));
      console.log(`Rendered ${slide.name} (${slide.width}x${slide.height}, ${fs.statSync(outFile).size} bytes)`);
    }
    cdp.close();
  } finally {
    try { proc.kill("SIGKILL"); } catch {}
    server.close();
    await new Promise((r) => setTimeout(r, 350));
    try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch {}
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
