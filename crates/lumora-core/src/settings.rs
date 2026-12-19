use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::color::RgbaColor;
use crate::data::DockPinnedApp;
use crate::themes::{THEME_PALETTES, find_theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopCenter,
    TopLeft,
    TopRight,
    BottomCenter,
    BottomLeft,
    BottomRight,
}

impl Position {
    pub fn is_bottom(self) -> bool {
        matches!(self, Self::BottomCenter | Self::BottomLeft | Self::BottomRight)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeStyle {
    Notch,
    Pill,
    Win11,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeLightMode {
    Off,
    Comet,
    TwinComets,
    Breathe,
    AudioPulse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccentMode {
    Auto,
    System,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnimationStyle {
    Smooth,
    Default,
    Bouncy,
    Snappy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgressStyle {
    Slim,
    Wavy,
    Squiggle,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpectrumStyle {
    Bars,
    Orb,
    Plasma,
    Led,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackdropMaterial {
    None,
    Blur,
    Acrylic,
    LiquidGlass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockEdge {
    Bottom,
    Left,
    Right,
}

impl Default for DockEdge {
    fn default() -> Self {
        Self::Bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContourBorderMode {
    Default,
    Auto,
    Borderless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClockFormat {
    System,
    #[serde(rename = "12h")]
    Hour12,
    #[serde(rename = "24h")]
    Hour24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalendarAccent {
    Cobalt,
    Accent,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Master toggle
    pub enabled: bool,

    // Placement & Geometry
    pub position: Position,
    /// 0 = Primary display, -1 = Follow cursor, 1..N = Monitor index
    pub target_monitor: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub separate_expanded_offset_y: bool,
    pub offset_y_expanded: i32,
    pub shape_style: ShapeStyle,
    pub size_scale: f32,
    pub auto_dpi_scale: bool,
    pub contour_border_mode: ContourBorderMode,
    pub border_merged_mode: bool,

    // Theme & Material
    pub theme_preset: String,
    pub pill_bg_hex: String,
    pub text_primary_hex: String,
    pub text_secondary_hex: String,
    pub contour_border_hex: String,
    pub accent_mode: AccentMode,
    pub custom_accent_hex: String,
    pub calendar_accent: CalendarAccent,
    pub backdrop_material: BackdropMaterial,
    pub backdrop_tint: f32,
    pub backdrop_fill_opacity: f32,
    pub pill_opacity: f32,
    pub tint_intensity: f32,
    pub material_depth: bool,
    pub drop_shadow: bool,
    pub accent_bloom: f32,
    pub text_scale: f32,
    pub font_family: String,
    pub clock_accent_glow: bool,

    // Motion & Audio Visualizers
    pub target_fps: u32,
    pub animation_style: AnimationStyle,
    pub animation_speed: f32,
    pub progress_style: ProgressStyle,
    pub spectrum_style: SpectrumStyle,
    pub expanded_media_transitions: bool,
    pub pill_cover_spin: bool,

    // Active v1.0.0 Modules
    pub media: bool,
    pub media_auto_expand: bool,
    pub media_expand_blocklist: Vec<String>,
    pub volume: bool,
    pub brightness: bool,
    pub battery: bool,
    pub progress: bool,
    pub clipboard: bool,
    pub notifications: bool,
    pub notification_respect_dnd: bool,
    pub caps_lock: bool,
    pub timer: bool,
    pub bluetooth_indicator: bool,
    pub bluetooth_show_battery: bool,
    pub do_not_disturb_indicator: bool,
    pub privacy_dots: bool,
    pub privacy_dots_mic: bool,
    pub privacy_dots_cam: bool,
    pub privacy_dots_pulse: bool,
    pub mic_dot_hex: String,
    pub cam_dot_hex: String,
    pub hardware_monitor: bool,
    pub show_seconds: bool,
    pub clock_format: ClockFormat,
    pub date_first: bool,
    pub media_pill_clock: bool,
    pub file_tray: bool,

    // Behavior & Shortcuts
    pub always_on_top: bool,
    pub expand_on_hover: bool,
    pub unhide_on_hover: bool,
    pub auto_hide_fullscreen: bool,
    pub auto_slim_maximized: bool,
    pub auto_hide_idle_seconds: u32,
    pub launch_at_startup: bool,
    pub hide_show_hotkey_enabled: bool,
    /// One of: "ctrl_alt", "ctrl_shift", "alt_shift", "win_alt", "ctrl_alt_shift"
    pub hide_show_modifiers: String,
    /// Single character A-Z or 0-9
    pub hide_show_key: String,
    pub language: String,

    // Companion Identity & v2 Capabilities
    pub display_name: String,
    pub avatar_id: String,
    pub avatar_ring_hex: String,
    pub edge_light_mode: EdgeLightMode,
    pub module_order: Vec<String>,
    pub disabled_modules: Vec<String>,
    pub drag_to_wake_shelf: bool,
    pub privacy_shield: bool,
    pub auto_profile_games: bool,
    pub auto_profile_meetings: bool,
    pub command_bar_hotkey_enabled: bool,
    pub command_bar_modifiers: String,
    pub command_bar_key: String,
    pub screen_time_enabled: bool,
    pub notes_enabled: bool,
    pub show_speed_in_pill: bool,
    pub tray_dock_enabled: bool,
    pub quick_actions_enabled: bool,
    pub enabled_quick_tools: Vec<String>,
    pub pinned_tray_apps: Vec<String>,
    // v3.0 Clean-Room Parity & Apple Glass Upgrades
    pub synced_lyrics_enabled: bool,
    pub inline_media_volume: bool,
    pub quick_controls_enabled: bool,
    pub calendar_enabled: bool,
    pub calendar_ics_url: String,
    pub launcher_show_recents: bool,
    pub dock_enabled: bool,
    pub dock_replace_taskbar: bool,
    pub dock_auto_hide: bool,
    pub dock_magnification: f32,
    pub dock_size: f32,
    pub dock_edge: DockEdge,
    pub dock_only_apps_pill: bool,
    pub dock_show_widgets: bool,
    pub dock_multi_monitor: bool,
    pub dock_left_widgets: Vec<String>,
    pub dock_right_widgets: Vec<String>,
    pub notch_bento_widgets: Vec<String>,
    pub dock_pinned_apps: Vec<DockPinnedApp>,
    // Lumora Desktop Suite, Liquid Glass Craft, Profiles & Live Widgets
    pub active_profile: String,
    pub glass_refraction: f32,
    pub live_window_glass: bool,
    pub auto_sunset_theme: bool,
    pub active_wallpaper_id: String,
    pub launchpad_win_key: bool,
    pub spotlight_enabled: bool,
    pub keep_awake_enabled: bool,
    pub music_sync_focus: bool,
    pub pomodoro_work_mins: u32,
    pub pomodoro_break_mins: u32,
    pub battery_alert_pct: u8,
    pub temp_alert_c: u8,
    pub storage_alert_pct: u8,
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    pub github_username: String,
    pub leetcode_username: String,
    pub currency_base: String,
    pub currency_target: String,
    pub stock_symbols: String,
    pub prayer_enabled: bool,
    pub prayer_city: String,
    pub prayer_lat: f64,
    pub prayer_lon: f64,
    pub prayer_tz_hours: f64,
    pub folder_stack_path: String,
    pub auto_check_updates: bool,
    pub skipped_update_version: String,

    // Multi-Page Glass Studio & Module Deck Fields
    pub home_work_mode: bool,
    pub retro_cassette_mode: bool,
    pub notch_light_mode: bool,
    pub notch_open_last_page: bool,
    pub last_notch_page: usize,
    pub notch_pages_enabled: Vec<String>,
    pub dock_module_style: bool,
    pub dock_stop_windows_above: bool,
    pub water_goal_ml: u32,
    pub water_reminder_mins: u32,
    pub ai_provider: String,
    pub accent_from_wallpaper: bool,

    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        let base = &THEME_PALETTES[0];
        Self {
            enabled: true,

            position: Position::TopCenter,
            target_monitor: 0,
            offset_x: 0,
            offset_y: 0,
            separate_expanded_offset_y: false,
            offset_y_expanded: 10,
            shape_style: ShapeStyle::Notch,
            size_scale: 1.0,
            auto_dpi_scale: true,
            contour_border_mode: ContourBorderMode::Default,
            border_merged_mode: false,

            theme_preset: base.id.to_string(),
            pill_bg_hex: base.bg_hex.to_string(),
            text_primary_hex: base.fg_hex.to_string(),
            text_secondary_hex: base.secondary_hex.to_string(),
            contour_border_hex: base.border_hex.to_string(),
            accent_mode: AccentMode::Auto,
            custom_accent_hex: base.accent_hex.to_string(),
            calendar_accent: CalendarAccent::Accent,
            backdrop_material: BackdropMaterial::LiquidGlass,
            backdrop_tint: 0.55,
            backdrop_fill_opacity: 0.88,
            pill_opacity: 0.94,
            tint_intensity: 0.72,
            material_depth: true,
            drop_shadow: true,
            accent_bloom: 1.0,
            text_scale: 1.0,
            font_family: "Segoe UI Variable Display".to_string(),
            clock_accent_glow: true,

            target_fps: 0,
            animation_style: AnimationStyle::Default,
            animation_speed: 1.0,
            progress_style: ProgressStyle::Slim,
            spectrum_style: SpectrumStyle::Bars,
            expanded_media_transitions: true,
            pill_cover_spin: true,

            media: true,
            media_auto_expand: false,
            media_expand_blocklist: Vec::new(),
            volume: true,
            brightness: true,
            battery: true,
            progress: true,
            clipboard: true,
            notifications: true,
            notification_respect_dnd: true,
            caps_lock: true,
            timer: true,
            bluetooth_indicator: true,
            bluetooth_show_battery: true,
            do_not_disturb_indicator: true,
            privacy_dots: true,
            privacy_dots_mic: true,
            privacy_dots_cam: true,
            privacy_dots_pulse: true,
            mic_dot_hex: "#EF4444".to_string(),
            cam_dot_hex: "#22C55E".to_string(),
            hardware_monitor: true,
            show_seconds: false,
            clock_format: ClockFormat::System,
            date_first: false,
            media_pill_clock: false,
            file_tray: true,

            always_on_top: true,
            expand_on_hover: true,
            unhide_on_hover: false,
            auto_hide_fullscreen: true,
            auto_slim_maximized: true,
            auto_hide_idle_seconds: 0,
            launch_at_startup: true,
            hide_show_hotkey_enabled: true,
            hide_show_modifiers: "ctrl_alt".to_string(),
            hide_show_key: "D".to_string(),
            language: "auto".to_string(),

            display_name: "Lumora".to_string(),
            avatar_id: "boy_01".to_string(),
            avatar_ring_hex: "#22D3EE".to_string(),
            edge_light_mode: EdgeLightMode::Off,
            module_order: vec![
                "overview".to_string(),
                "shelf".to_string(),
                "clipboard".to_string(),
                "focus".to_string(),
                "system".to_string(),
            ],
            disabled_modules: Vec::new(),
            drag_to_wake_shelf: true,
            privacy_shield: false,
            auto_profile_games: false,
            auto_profile_meetings: false,
            command_bar_hotkey_enabled: true,
            command_bar_modifiers: "ctrl_alt".to_string(),
            command_bar_key: "SPACE".to_string(),
            screen_time_enabled: true,
            notes_enabled: true,
            show_speed_in_pill: true,
            tray_dock_enabled: true,
            quick_actions_enabled: true,
            enabled_quick_tools: vec![
                "taskmgr".to_string(),
                "snip".to_string(),
                "lock".to_string(),
                "display".to_string(),
            ],
            pinned_tray_apps: vec![
                "Discord".to_string(),
                "WhatsApp".to_string(),
                "OneDrive".to_string(),
                "NVIDIA".to_string(),
                "Security".to_string(),
            ],
            synced_lyrics_enabled: true,
            inline_media_volume: true,
            quick_controls_enabled: true,
            calendar_enabled: true,
            calendar_ics_url: String::new(),
            launcher_show_recents: true,
            dock_enabled: true,
            dock_replace_taskbar: false,
            dock_auto_hide: false,
            dock_magnification: 1.35,
            dock_size: 46.0,
            dock_edge: DockEdge::Bottom,
            dock_only_apps_pill: false,
            dock_show_widgets: true,
            dock_multi_monitor: false,
            dock_left_widgets: vec![
                "pomodoro".to_string(),
                "now-playing".to_string(),
            ],
            dock_right_widgets: vec![
                "weather".to_string(),
                "cpu".to_string(),
                "clock".to_string(),
            ],
            notch_bento_widgets: vec![
                "pomodoro".to_string(),
                "todos".to_string(),
                "notes".to_string(),
                "weather".to_string(),
                "ai-limits".to_string(),
                "cpu".to_string(),
                "day-timeline".to_string(),
                "keep-awake".to_string(),
            ],
            dock_pinned_apps: vec![
                DockPinnedApp {
                    id: "explorer".to_string(),
                    name: "Files".to_string(),
                    target: "explorer.exe".to_string(),
                },
                DockPinnedApp {
                    id: "edge".to_string(),
                    name: "Browser".to_string(),
                    target: "msedge.exe".to_string(),
                },
                DockPinnedApp {
                    id: "terminal".to_string(),
                    name: "Terminal".to_string(),
                    target: "wt.exe".to_string(),
                },
                DockPinnedApp {
                    id: "settings".to_string(),
                    name: "Settings".to_string(),
                    target: "ms-settings:".to_string(),
                },
                DockPinnedApp {
                    id: "taskmgr".to_string(),
                    name: "Activity".to_string(),
                    target: "taskmgr.exe".to_string(),
                },
            ],
            active_profile: "build".to_string(),
            glass_refraction: 1.15,
            live_window_glass: false,
            auto_sunset_theme: false,
            active_wallpaper_id: "aurora".to_string(),
            launchpad_win_key: false,
            spotlight_enabled: true,
            keep_awake_enabled: false,
            music_sync_focus: true,
            pomodoro_work_mins: 25,
            pomodoro_break_mins: 5,
            battery_alert_pct: 20,
            temp_alert_c: 88,
            storage_alert_pct: 90,
            weather_city: "New York".to_string(),
            weather_lat: 40.7128,
            weather_lon: -74.0060,
            github_username: String::new(),
            leetcode_username: String::new(),
            currency_base: "USD".to_string(),
            currency_target: "EUR".to_string(),
            stock_symbols: "NVDA,AAPL,MSFT".to_string(),
            prayer_enabled: false,
            prayer_city: "London".to_string(),
            prayer_lat: 51.5074,
            prayer_lon: -0.1278,
            prayer_tz_hours: 0.0,
            folder_stack_path: String::new(),
            auto_check_updates: true,
            skipped_update_version: String::new(),
            home_work_mode: false,
            retro_cassette_mode: false,
            notch_light_mode: false,
            notch_open_last_page: false,
            last_notch_page: 0,
            notch_pages_enabled: vec![
                "home", "music", "focus", "water", "shelf", "tasks",
                "calendar", "weather", "prayer", "finance", "control", "tools",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            dock_module_style: true,
            dock_stop_windows_above: false,
            water_goal_ml: 2000,
            water_reminder_mins: 45,
            ai_provider: "Local Commands".to_string(),
            accent_from_wallpaper: false,
            extra: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.size_scale = self.size_scale.clamp(0.65, 2.0);
        self.dock_magnification = self.dock_magnification.clamp(1.0, 1.8);
        self.dock_size = self.dock_size.clamp(34.0, 68.0);
        self.offset_x = self.offset_x.clamp(-1200, 1200);
        self.offset_y = self.offset_y.clamp(-400, 800);
        self.offset_y_expanded = self.offset_y_expanded.clamp(-400, 800);
        self.backdrop_tint = self.backdrop_tint.clamp(0.0, 1.0);
        self.backdrop_fill_opacity = self.backdrop_fill_opacity.clamp(0.15, 1.0);
        self.pill_opacity = self.pill_opacity.clamp(0.35, 1.0);
        self.tint_intensity = self.tint_intensity.clamp(0.0, 1.0);
        self.accent_bloom = self.accent_bloom.clamp(0.0, 2.0);
        self.text_scale = self.text_scale.clamp(0.75, 1.5);
        self.animation_speed = self.animation_speed.clamp(0.4, 2.5);
        if self.target_fps > 240 {
            self.target_fps = 240;
        }
        if self.position.is_bottom() && matches!(self.shape_style, ShapeStyle::Notch | ShapeStyle::Line) {
            self.shape_style = ShapeStyle::Pill;
        }
        let default_mods = [
            "overview", "shelf", "clipboard", "focus", "system",
        ];
        self.module_order.retain(|m| default_mods.contains(&m.as_str()));
        self.disabled_modules.retain(|m| default_mods.contains(&m.as_str()));
        if self.module_order.is_empty() {
            self.module_order = default_mods.iter().map(|s| s.to_string()).collect();
        } else {
            for m in &default_mods {
                if !self.module_order.iter().any(|x| x == m) {
                    self.module_order.push((*m).to_string());
                }
            }
        }
        if self.mic_dot_hex.eq_ignore_ascii_case("#FF9500") {
            self.mic_dot_hex = "#EF4444".to_string();
        }
        if self.display_name.trim().is_empty() {
            self.display_name = "Lumora".to_string();
        }
        if self.hide_show_key.len() != 1 {
            self.hide_show_key = "D".to_string();
        } else {
            self.hide_show_key = self.hide_show_key.to_uppercase();
        }
        self
    }

    pub fn apply_theme_preset(&mut self, id: &str) {
        if let Some(p) = find_theme(id) {
            self.theme_preset = p.id.to_string();
            self.pill_bg_hex = p.bg_hex.to_string();
            self.text_primary_hex = p.fg_hex.to_string();
            self.text_secondary_hex = p.secondary_hex.to_string();
            self.contour_border_hex = p.border_hex.to_string();
            if self.accent_mode != AccentMode::Custom {
                self.custom_accent_hex = p.accent_hex.to_string();
            }
        } else if id.eq_ignore_ascii_case("custom") {
            self.theme_preset = "custom".to_string();
        }
    }

    pub fn resolved_colors(&self) -> ResolvedThemeColors {
        let preset = find_theme(&self.theme_preset);
        let fallback_bg = RgbaColor::from_hex(
            preset.map(|p| p.bg_hex).unwrap_or("#06080E"),
            RgbaColor::new(0.024, 0.031, 0.055, 1.0),
        );
        let fallback_fg = RgbaColor::from_hex(
            preset.map(|p| p.fg_hex).unwrap_or("#F1F5F9"),
            RgbaColor::new(0.945, 0.961, 0.976, 1.0),
        );
        let fallback_sec = RgbaColor::from_hex(
            preset.map(|p| p.secondary_hex).unwrap_or("#94A3B8"),
            RgbaColor::new(0.580, 0.639, 0.722, 1.0),
        );
        let fallback_border = RgbaColor::from_hex(
            preset.map(|p| p.border_hex).unwrap_or("#1B3B78"),
            RgbaColor::new(0.106, 0.231, 0.471, 1.0),
        );
        let fallback_accent = RgbaColor::from_hex(
            preset.map(|p| p.accent_hex).unwrap_or("#22D3EE"),
            RgbaColor::new(0.133, 0.827, 0.933, 1.0),
        );

        ResolvedThemeColors {
            bg: RgbaColor::from_hex(&self.pill_bg_hex, fallback_bg),
            fg: RgbaColor::from_hex(&self.text_primary_hex, fallback_fg),
            secondary: RgbaColor::from_hex(&self.text_secondary_hex, fallback_sec),
            border: RgbaColor::from_hex(&self.contour_border_hex, fallback_border),
            accent: RgbaColor::from_hex(&self.custom_accent_hex, fallback_accent),
            mic_dot: RgbaColor::from_hex(&self.mic_dot_hex, RgbaColor::new(0.937, 0.267, 0.267, 1.0)),
            cam_dot: RgbaColor::from_hex(&self.cam_dot_hex, RgbaColor::new(0.133, 0.773, 0.369, 1.0)),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedThemeColors {
    pub bg: RgbaColor,
    pub fg: RgbaColor,
    pub secondary: RgbaColor,
    pub border: RgbaColor,
    pub accent: RgbaColor,
    pub mic_dot: RgbaColor,
    pub cam_dot: RgbaColor,
}
