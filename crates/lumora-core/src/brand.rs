//! Studio and product constants for Lumora Island.

pub const STUDIO_NAME: &str = "CODE & CHAOS";
pub const STUDIO_TAGLINE: &str = "we build stuff.";
pub const STUDIO_TEAM_SUMMARY: &str = "Independent collective of three developers";
pub const PRODUCT_NAME: &str = "Lumora Island";
pub const PRODUCT_TAGLINE: &str = "Liquid Glass & Live Widgets.";
pub const PRODUCT_DESCRIPTION: &str = "Liquid Glass Dynamic Top Island, Launchpad, and 116 live widgets for Windows.";
pub const PRODUCT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LICENSE_SUMMARY: &str = "Code & Chaos Source-Available View-Only License (All Rights Reserved)";

pub const APP_DATA_DIR_NAME: &str = "LumoraIsland";
pub const INSTALL_DIR_NAME: &str = "Lumora Island";
pub const SETTINGS_FILE_NAME: &str = "settings.json";
pub const DATA_FILE_NAME: &str = "lumora_data.json";
pub const DATA_BACKUP_FILE_NAME: &str = "lumora_data.bak.json";
pub const AVATARS_DIR_NAME: &str = "avatars";
pub const SHELF_DIR_NAME: &str = "shelf";
pub const WALLPAPERS_DIR_NAME: &str = "wallpapers";
pub const SCREENTIME_DIR_NAME: &str = "screentime";
pub const PORTABLE_MARKER_NAME: &str = "lumora.portable";
pub const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/codeandchaos-studio/Lumora-Island/releases/latest";
pub const OFFICIAL_WEBSITE_URL: &str = "https://lumoraisland.codeandchaos.dpdns.org/";
pub const GITHUB_REPO_URL: &str = "https://github.com/codeandchaos-studio/Lumora-Island";
pub const PRIVACY_POLICY_URL: &str = "https://codeandchaos.dpdns.org/privacy/lumora-island";
pub const SUPPORT_EMAIL: &str = "codeandchaos.studio@gmail.com";
pub const STORE_ID: &str = "9N9QK7WCFTPV";
pub const STORE_URL: &str = "https://apps.microsoft.com/detail/9N9QK7WCFTPV";
pub const STORE_PROTOCOL_URL: &str = "ms-windows-store://pdp/?productid=9N9QK7WCFTPV";

pub const OVERLAY_MUTEX_NAME: &str = "Local\\LumoraIslandOverlayMutex";
pub const CONTROL_MUTEX_NAME: &str = "Local\\LumoraIslandControlMutex";
pub const SETTINGS_EVENT_NAME: &str = "Local\\LumoraIslandSettingsChanged";
pub const DATA_CHANGED_EVENT_NAME: &str = "Local\\LumoraIslandDataChanged";
pub const CONTROL_WAKE_EVENT_NAME: &str = "Local\\LumoraIslandControlWake";
pub const TOGGLE_VISIBILITY_EVENT_NAME: &str = "Local\\LumoraIslandToggleVisibility";

pub const STARTUP_REG_VALUE: &str = "LumoraIsland";
pub const UNINSTALL_REG_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LumoraIsland";

pub const BRAND_OBSIDIAN_HEX: &str = "#05070B";
pub const BRAND_SURFACE_HEX: &str = "#0B101B";
pub const BRAND_COBALT_HEX: &str = "#1D63FF";
pub const BRAND_CYAN_HEX: &str = "#22D3EE";
pub const BRAND_ICE_TEXT_HEX: &str = "#F1F5F9";
