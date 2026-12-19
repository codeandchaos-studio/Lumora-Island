//! Complete Lumora Island 110+ Live Widget Catalog, 12 Categories, Profiles, and Auto-Trigger definitions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetCategory {
    Clocks,
    Productivity,
    System,
    AppsAndFiles,
    MediaAndAudio,
    Developer,
    Ai,
    Analytics,
    Social,
    Stocks,
    Finance,
    Weather,
}

impl WidgetCategory {
    pub const ALL: &'static [WidgetCategory] = &[
        Self::Clocks,
        Self::Productivity,
        Self::System,
        Self::AppsAndFiles,
        Self::MediaAndAudio,
        Self::Developer,
        Self::Ai,
        Self::Analytics,
        Self::Social,
        Self::Stocks,
        Self::Finance,
        Self::Weather,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clocks => "Clocks",
            Self::Productivity => "Productivity",
            Self::System => "System",
            Self::AppsAndFiles => "Apps & Files",
            Self::MediaAndAudio => "Media & Audio",
            Self::Developer => "Developer",
            Self::Ai => "AI",
            Self::Analytics => "Analytics",
            Self::Social => "Social",
            Self::Stocks => "Stocks",
            Self::Finance => "Finance",
            Self::Weather => "Weather",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetSlot {
    DockLeft,
    DockRight,
    NotchBento,
}

pub struct WidgetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: WidgetCategory,
    pub summary: &'static str,
    pub default_slot: WidgetSlot,
    pub credential_key: Option<&'static str>,
    pub featured: bool,
}

pub const WIDGET_CATALOG: &[WidgetDef] = &[
    // --- 1. Clocks (16) ---
    WidgetDef { id: "clock", name: "Clock", category: WidgetCategory::Clocks, summary: "Crisp Liquid Glass digital clock with optional seconds.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "flip-clock", name: "Flip Clock", category: WidgetCategory::Clocks, summary: "Split-flap retro typography time card.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "coral-clock", name: "Coral Clock", category: WidgetCategory::Clocks, summary: "Vibrant dual-tone headline clock with soft glass ring.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "world-clocks", name: "World Clocks", category: WidgetCategory::Clocks, summary: "Compare up to four global timezones at a glance.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "7-days", name: "7 Days", category: WidgetCategory::Clocks, summary: "Compact rolling 7-day calendar strip.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "world-time", name: "World Time", category: WidgetCategory::Clocks, summary: "Quick UTC & city timezone offset badge.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "today", name: "Today", category: WidgetCategory::Clocks, summary: "Day name, date, and upcoming agenda count.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "date", name: "Date", category: WidgetCategory::Clocks, summary: "Minimal day and month chip.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "day-number", name: "Day Number", category: WidgetCategory::Clocks, summary: "Day-of-year counter (`Day 214 / 365`).", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "analog", name: "Analog", category: WidgetCategory::Clocks, summary: "Clean sweeping-hand Liquid Glass dial.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "analog-classic", name: "Analog Classic", category: WidgetCategory::Clocks, summary: "12-tick serif watch dial in frosted bezel.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "world-clock", name: "World Clock", category: WidgetCategory::Clocks, summary: "Pinned remote team city clock.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "segment-clock", name: "Segment Clock", category: WidgetCategory::Clocks, summary: "Precision LED seven-segment clock tile.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "clock-weather", name: "Clock & Weather", category: WidgetCategory::Clocks, summary: "Combined live time + current city temperature.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "day-progress", name: "Day Progress", category: WidgetCategory::Clocks, summary: "Percentage of daylight & work hours elapsed today.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "month-progress", name: "Month Progress", category: WidgetCategory::Clocks, summary: "Visual progress meter for the current month.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "year-progress", name: "Year Progress", category: WidgetCategory::Clocks, summary: "Clean annual progress ring and remaining days.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 2. Productivity (9 + Companion Faces) ---
    WidgetDef { id: "calendar", name: "Calendar", category: WidgetCategory::Productivity, summary: "Local `.ics` agenda with next event countdown.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: true },
    WidgetDef { id: "day-timeline", name: "Day Timeline", category: WidgetCategory::Productivity, summary: "24h line showing hourly PC activity, sunrise, and sunset.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "screen-time", name: "Screen Time", category: WidgetCategory::Productivity, summary: "Today's time at PC hour-by-hour and per-app breakdown.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "window-layouts", name: "Window Layouts", category: WidgetCategory::Productivity, summary: "Save multi-monitor window rects & restore in 1 click.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: true },
    WidgetDef { id: "pomodoro", name: "Pomodoro", category: WidgetCategory::Productivity, summary: "Focus timer with session rounds and music-sync.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: true },
    WidgetDef { id: "timer", name: "Timer", category: WidgetCategory::Productivity, summary: "Custom countdown timer with Island alert ring.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "stopwatch", name: "Stopwatch", category: WidgetCategory::Productivity, summary: "Millisecond lap stopwatch right on your dock.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "todos", name: "Todos", category: WidgetCategory::Productivity, summary: "Next open task with ring progress; tick off inline.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: true },
    WidgetDef { id: "notes", name: "Notes", category: WidgetCategory::Productivity, summary: "Auto-saved local scratchpad & natural reminders.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "companion-faces", name: "Display & Companion Faces", category: WidgetCategory::Productivity, summary: "Display name, 26 Companion avatars, custom photo & confidence ring.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: true },
    WidgetDef { id: "prayer-sun", name: "Prayer Times & Sun Arc", category: WidgetCategory::Productivity, summary: "Offline prayer countdown, solar horizon arc & city switcher.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 3. System (24) ---
    WidgetDef { id: "battery", name: "Battery", category: WidgetCategory::System, summary: "Clean AC/charge pill and time remaining.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "battery-ring", name: "Battery Ring", category: WidgetCategory::System, summary: "Circular Liquid Glass percentage halo.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "battery-core", name: "Battery Core", category: WidgetCategory::System, summary: "Solid charge level capsule with charging pulse.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "battery-dots", name: "Battery Dots", category: WidgetCategory::System, summary: "Segmented 5-dot charge strip.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "battery-gauge", name: "Battery Gauge", category: WidgetCategory::System, summary: "Arc meter with low-battery warning threshold.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "device-batteries", name: "Device Batteries", category: WidgetCategory::System, summary: "Connected Bluetooth headphones, mouse, and keyboard power.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "tray", name: "Background Tray", category: WidgetCategory::System, summary: "Hidden Windows notification tray icons mirrored in a grid.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "language", name: "Input Language", category: WidgetCategory::System, summary: "Active keyboard layout badge (`EN`, `DE`, etc.).", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "quick-toggles", name: "Quick Toggles", category: WidgetCategory::System, summary: "Wi-Fi, Bluetooth, Night Light, Airplane & Hotspot popover.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "brightness", name: "Brightness", category: WidgetCategory::System, summary: "Instant display brightness slider HUD.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "theme-toggle", name: "Theme Toggle", category: WidgetCategory::System, summary: "Switch Windows Light/Dark theme and Lumora surface in 1 click.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "show-desktop", name: "Show Desktop", category: WidgetCategory::System, summary: "Tuck every window away and restore with one click.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "notifications", name: "Notifications", category: WidgetCategory::System, summary: "Live mirrored Windows alerts and Control Center inbox.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "keyboard", name: "On-Screen Keyboard", category: WidgetCategory::System, summary: "Launch Windows Touch Keyboard in one tap.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "dnd", name: "Do Not Disturb", category: WidgetCategory::System, summary: "Toggle Focus Assist / alert silencing.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "cpu", name: "CPU", category: WidgetCategory::System, summary: "Live processor load percentage & sparkline.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "ram", name: "RAM", category: WidgetCategory::System, summary: "Live memory consumption and available GB.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "system-stats", name: "System Stats", category: WidgetCategory::System, summary: "Combined CPU, RAM, GPU/Temp, and Network ring tile.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "top-cpu", name: "Top CPU", category: WidgetCategory::System, summary: "Highlights highest-CPU foreground or background app.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "top-ram", name: "Top RAM", category: WidgetCategory::System, summary: "Shows heaviest memory consumer with quick end-task.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "top-apps", name: "Top Apps", category: WidgetCategory::System, summary: "Live top 3 active applications ranking.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "temperature", name: "Temperature", category: WidgetCategory::System, summary: "Thermal sensor readout with spike alert trigger.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "network", name: "Live Net Speed", category: WidgetCategory::System, summary: "Real-time download/upload KB/s & Wi-Fi SSID signal.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "wallpaper", name: "4K Wallpapers", category: WidgetCategory::System, summary: "Current backdrop + 1-click Shuffle from bundled & custom 4K packs.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "keep-awake", name: "Coffee Keep-Awake", category: WidgetCategory::System, summary: "Prevent Windows display & sleep timeout while toggled active.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 4. Apps & Files (9) ---
    WidgetDef { id: "recently-opened", name: "Recently Opened", category: WidgetCategory::AppsAndFiles, summary: "10 most recent apps, folders, and Spotlight items.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "recycle-bin", name: "Recycle Bin", category: WidgetCategory::AppsAndFiles, summary: "Open or empty Windows Recycle Bin in one click.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "search", name: "Search / Spotlight", category: WidgetCategory::AppsAndFiles, summary: "Instant launcher (`Alt+Space`), web search, and math.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "storage", name: "SSD Storage", category: WidgetCategory::AppsAndFiles, summary: "C: Drive free/used capacity ring with low-space alert.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "screenshot", name: "Screenshot", category: WidgetCategory::AppsAndFiles, summary: "1-click area snip (`Ctrl+Shift+4`) and Snipping Tool.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "recent-screenshots", name: "Recent Screenshots", category: WidgetCategory::AppsAndFiles, summary: "Latest captures ready for Spacebar Quick Look or drag-out.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "downloads", name: "Downloads", category: WidgetCategory::AppsAndFiles, summary: "Newest downloaded files in a fan-out Liquid Glass popover.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "folder-stack", name: "Folder Stack", category: WidgetCategory::AppsAndFiles, summary: "Custom folder stack with Spacebar Quick Look & drag-out.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "file-shelf", name: "File Shelf & Beam QR", category: WidgetCategory::AppsAndFiles, summary: "Drop tray with drag-out & same-Wi-Fi phone transfer QR.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 5. Media & Audio (7 + Conferencing) ---
    WidgetDef { id: "now-playing", name: "Now Playing", category: WidgetCategory::MediaAndAudio, summary: "Full album glow, wavy scrubber, lyrics & inline volume.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: true },
    WidgetDef { id: "now-playing-compact", name: "Now Playing Compact", category: WidgetCategory::MediaAndAudio, summary: "2-line dock strip with cover & play/pause.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "now-playing-mini", name: "Now Playing Mini", category: WidgetCategory::MediaAndAudio, summary: "Tiny rotating disc pill with track tooltip.", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "now-playing-bar", name: "Now Playing Bar", category: WidgetCategory::MediaAndAudio, summary: "Horizontal progress bar under track title.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "volume-control", name: "Volume Control", category: WidgetCategory::MediaAndAudio, summary: "Master Windows volume meter & quick scroll control.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "microphone", name: "Conferencing & Mic", category: WidgetCategory::MediaAndAudio, summary: "Red Mic / Green Cam capture dots, 1-click mute & test.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "voice-memo", name: "Voice Memo", category: WidgetCategory::MediaAndAudio, summary: "Instant WAV voice note capture (`Ctrl+Alt+M`).", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 6. Developer (9) ---
    WidgetDef { id: "github-activity", name: "GitHub Activity", category: WidgetCategory::Developer, summary: "Contribution heatmap and daily commit streak.", default_slot: WidgetSlot::DockLeft, credential_key: Some("github"), featured: true },
    WidgetDef { id: "github", name: "GitHub", category: WidgetCategory::Developer, summary: "Public repo stars, followers, and latest commits.", default_slot: WidgetSlot::DockRight, credential_key: Some("github"), featured: false },
    WidgetDef { id: "github-overview", name: "GitHub Overview", category: WidgetCategory::Developer, summary: "Combined PRs, repos, and contribution summary.", default_slot: WidgetSlot::NotchBento, credential_key: Some("github"), featured: false },
    WidgetDef { id: "leetcode", name: "LeetCode", category: WidgetCategory::Developer, summary: "Public solved count (Easy / Medium / Hard) & streak.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "commands", name: "Commands", category: WidgetCategory::Developer, summary: "Pin terminal commands & localhost port checks (`:4173`).", default_slot: WidgetSlot::DockLeft, credential_key: None, featured: false },
    WidgetDef { id: "supabase", name: "Supabase", category: WidgetCategory::Developer, summary: "Project status and connection health (API token).", default_slot: WidgetSlot::NotchBento, credential_key: Some("supabase"), featured: false },
    WidgetDef { id: "linear", name: "Linear", category: WidgetCategory::Developer, summary: "Assigned active issues count (Linear API key).", default_slot: WidgetSlot::NotchBento, credential_key: Some("linear"), featured: false },
    WidgetDef { id: "resend", name: "Resend", category: WidgetCategory::Developer, summary: "Recent transactional emails status (Resend key).", default_slot: WidgetSlot::NotchBento, credential_key: Some("resend"), featured: false },
    WidgetDef { id: "pro-dev-tools", name: "OCR / Color / QR / Calc", category: WidgetCategory::Developer, summary: "Screen OCR, 11x11 Color Picker, QR Studio & Unit Calc.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 7. AI (5) ---
    WidgetDef { id: "ai-limits", name: "AI Limits", category: WidgetCategory::Ai, summary: "Local Claude Code & Codex session usage + reset window.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "claude-usage", name: "Claude Usage", category: WidgetCategory::Ai, summary: "Reads local Claude Code session logs automatically.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "chatgpt-usage", name: "ChatGPT Codex Usage", category: WidgetCategory::Ai, summary: "Reads local Codex CLI 5h limit & session activity.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "deepseek-balance", name: "DeepSeek Balance", category: WidgetCategory::Ai, summary: "Live remaining API credit via DeepSeek token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("deepseek"), featured: false },
    WidgetDef { id: "glm-usage", name: "GLM Usage", category: WidgetCategory::Ai, summary: "API usage monitor via encrypted Zhipu/GLM token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("glm"), featured: false },

    // --- 8. Analytics (3) ---
    WidgetDef { id: "datafast-chart", name: "DataFast Chart", category: WidgetCategory::Analytics, summary: "Live visitors & revenue sparkline via DataFast key.", default_slot: WidgetSlot::NotchBento, credential_key: Some("datafast"), featured: false },
    WidgetDef { id: "plausible", name: "Plausible", category: WidgetCategory::Analytics, summary: "Realtime site visitors count via Plausible API key.", default_slot: WidgetSlot::NotchBento, credential_key: Some("plausible"), featured: false },
    WidgetDef { id: "dub", name: "Dub", category: WidgetCategory::Analytics, summary: "Short-link clicks counter via Dub API key.", default_slot: WidgetSlot::NotchBento, credential_key: Some("dub"), featured: false },

    // --- 9. Social (5) ---
    WidgetDef { id: "youtube", name: "YouTube", category: WidgetCategory::Social, summary: "Channel subscriber & view counter (YouTube key/ID).", default_slot: WidgetSlot::NotchBento, credential_key: Some("youtube"), featured: false },
    WidgetDef { id: "x-profile", name: "X Profile", category: WidgetCategory::Social, summary: "Followers & recent posts metric (X token).", default_slot: WidgetSlot::NotchBento, credential_key: Some("x"), featured: false },
    WidgetDef { id: "instagram", name: "Instagram", category: WidgetCategory::Social, summary: "Creator followers overview (Meta token).", default_slot: WidgetSlot::NotchBento, credential_key: Some("instagram"), featured: false },
    WidgetDef { id: "tiktok", name: "TikTok", category: WidgetCategory::Social, summary: "Public profile handle follower snapshot.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "discord-online", name: "Discord Online", category: WidgetCategory::Social, summary: "Server online member count via public invite code.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 10. Stocks & Crypto (3) ---
    WidgetDef { id: "crypto", name: "Crypto (BTC / ETH)", category: WidgetCategory::Stocks, summary: "Live 24h spot prices and % delta from Binance.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "stock-chart", name: "Stock Chart", category: WidgetCategory::Stocks, summary: "Ticker sparkline (`NVDA`, `AAPL`, etc.) via market feed.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "stock-watchlist", name: "Stock Watchlist", category: WidgetCategory::Stocks, summary: "Pinned multi-ticker price list.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },

    // --- 11. Finance (16) ---
    WidgetDef { id: "currency", name: "Currency (USD / EUR)", category: WidgetCategory::Finance, summary: "Live exchange rates across 30+ global currencies.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "total-revenue", name: "Total Revenue", category: WidgetCategory::Finance, summary: "Combined net total across connected commerce connectors.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "stripe", name: "Stripe", category: WidgetCategory::Finance, summary: "Today & 30d net balance via restricted Stripe key.", default_slot: WidgetSlot::DockRight, credential_key: Some("stripe"), featured: false },
    WidgetDef { id: "stripe-chart", name: "Stripe Chart", category: WidgetCategory::Finance, summary: "Daily payout/revenue trend bar via Stripe key.", default_slot: WidgetSlot::DockRight, credential_key: Some("stripe"), featured: true },
    WidgetDef { id: "polar", name: "Polar", category: WidgetCategory::Finance, summary: "Recent orders and net revenue via Polar token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("polar"), featured: false },
    WidgetDef { id: "polar-chart", name: "Polar Chart", category: WidgetCategory::Finance, summary: "Polar revenue trend card.", default_slot: WidgetSlot::NotchBento, credential_key: Some("polar"), featured: false },
    WidgetDef { id: "dodo-payments", name: "Dodo Payments", category: WidgetCategory::Finance, summary: "Live revenue readout via Dodo token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("dodo"), featured: false },
    WidgetDef { id: "dodo-payments-chart", name: "Dodo Payments Chart", category: WidgetCategory::Finance, summary: "Dodo revenue trend graph.", default_slot: WidgetSlot::NotchBento, credential_key: Some("dodo"), featured: false },
    WidgetDef { id: "shopify", name: "Shopify", category: WidgetCategory::Finance, summary: "Today's store orders & sales via Admin token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("shopify"), featured: false },
    WidgetDef { id: "shopify-chart", name: "Shopify Chart", category: WidgetCategory::Finance, summary: "Shopify sales curve tile.", default_slot: WidgetSlot::NotchBento, credential_key: Some("shopify"), featured: false },
    WidgetDef { id: "lemon-squeezy", name: "Lemon Squeezy", category: WidgetCategory::Finance, summary: "Store sales & MRR via Lemon Squeezy key.", default_slot: WidgetSlot::NotchBento, credential_key: Some("lemonsqueezy"), featured: false },
    WidgetDef { id: "lemon-squeezy-chart", name: "Lemon Squeezy Chart", category: WidgetCategory::Finance, summary: "Lemon Squeezy sales trend tile.", default_slot: WidgetSlot::NotchBento, credential_key: Some("lemonsqueezy"), featured: false },
    WidgetDef { id: "paddle", name: "Paddle", category: WidgetCategory::Finance, summary: "Transactions & MRR via Paddle token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("paddle"), featured: false },
    WidgetDef { id: "paddle-chart", name: "Paddle Chart", category: WidgetCategory::Finance, summary: "Paddle revenue trend curve.", default_slot: WidgetSlot::NotchBento, credential_key: Some("paddle"), featured: false },
    WidgetDef { id: "gumroad", name: "Gumroad", category: WidgetCategory::Finance, summary: "Product sales today & total via Gumroad token.", default_slot: WidgetSlot::NotchBento, credential_key: Some("gumroad"), featured: false },
    WidgetDef { id: "gumroad-chart", name: "Gumroad Chart", category: WidgetCategory::Finance, summary: "Gumroad sales bar graph.", default_slot: WidgetSlot::NotchBento, credential_key: Some("gumroad"), featured: false },

    // --- 12. Weather (6) ---
    WidgetDef { id: "weather", name: "Weather", category: WidgetCategory::Weather, summary: "Live temperature & condition via Open-Meteo.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: true },
    WidgetDef { id: "weather-details", name: "Weather Details", category: WidgetCategory::Weather, summary: "Feels-like, wind speed, humidity, and UV readout.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "today-forecast", name: "Today & Forecast", category: WidgetCategory::Weather, summary: "7-day high/low strip + rain alert.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "conditions", name: "Conditions", category: WidgetCategory::Weather, summary: "Clean icon and single-word sky summary.", default_slot: WidgetSlot::DockRight, credential_key: None, featured: false },
    WidgetDef { id: "hourly-weather", name: "Hourly", category: WidgetCategory::Weather, summary: "Next 8 hours rolling precipitation & temp.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
    WidgetDef { id: "sunrise-sunset", name: "Sunrise & Sunset", category: WidgetCategory::Weather, summary: "Local dawn and dusk times + solar arc.", default_slot: WidgetSlot::NotchBento, credential_key: None, featured: false },
];

pub struct DesktopProfilePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub material_id: &'static str,
    pub dock_left_widgets: &'static [&'static str],
    pub dock_right_widgets: &'static [&'static str],
}

pub const DESKTOP_PROFILES: &[DesktopProfilePreset] = &[
    DesktopProfilePreset {
        id: "focus",
        name: "Focus",
        subtitle: "Pomodoro timer, music & synced lyrics, and clean notes.",
        material_id: "midnight-glass",
        dock_left_widgets: &["pomodoro", "now-playing"],
        dock_right_widgets: &["notes", "weather", "clock"],
    },
    DesktopProfilePreset {
        id: "build",
        name: "Build & Dev",
        subtitle: "GitHub streak, CPU/RAM load, and local Claude/Codex limits.",
        material_id: "liquid-clear",
        dock_left_widgets: &["github-activity", "commands"],
        dock_right_widgets: &["cpu", "ai-limits", "clock"],
    },
    DesktopProfilePreset {
        id: "track",
        name: "Founders & Track",
        subtitle: "Revenue chart, stock/crypto watchlist, FX & Open-Meteo.",
        material_id: "acrylic-reflection",
        dock_left_widgets: &["stripe-chart", "currency"],
        dock_right_widgets: &["stock-chart", "weather", "clock"],
    },
    DesktopProfilePreset {
        id: "creators",
        name: "Creators & Stream",
        subtitle: "YouTube metrics, conferencing mute/cam dots & media controls.",
        material_id: "aurora",
        dock_left_widgets: &["now-playing", "microphone"],
        dock_right_widgets: &["youtube", "storage", "clock"],
    },
    DesktopProfilePreset {
        id: "gamers",
        name: "Gamers",
        subtitle: "Compact Gaming HUD pill, CPU/temp, net speed & auto-hide.",
        material_id: "midnight-glass",
        dock_left_widgets: &["system-stats"],
        dock_right_widgets: &["temperature", "network", "clock"],
    },
    DesktopProfilePreset {
        id: "students",
        name: "Students & Minimal",
        subtitle: "Focus timer, Todos ring, Quick Notes, and Day Timeline.",
        material_id: "porcelain-daylight",
        dock_left_widgets: &["pomodoro", "todos"],
        dock_right_widgets: &["day-progress", "notes", "clock"],
    },
];

pub fn find_widget(id: &str) -> Option<&'static WidgetDef> {
    WIDGET_CATALOG.iter().find(|w| w.id.eq_ignore_ascii_case(id))
}

pub fn find_profile(id: &str) -> Option<&'static DesktopProfilePreset> {
    DESKTOP_PROFILES.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}
