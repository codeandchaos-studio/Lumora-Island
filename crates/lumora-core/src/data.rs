use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::settings::Settings;

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipboardItem {
    pub id: u64,
    pub text: String,
    pub kind: String,
    pub pinned: bool,
    pub timestamp_unix: u64,
}

impl Default for ClipboardItem {
    fn default() -> Self {
        Self {
            id: 0,
            text: String::new(),
            kind: "Text".to_string(),
            pinned: false,
            timestamp_unix: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfItem {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub stack: String,
    pub added_unix: u64,
}

impl Default for ShelfItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            path: String::new(),
            size_bytes: 0,
            stack: "Work".to_string(),
            added_unix: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteItem {
    pub id: u64,
    pub text: String,
    pub done: bool,
    pub created_unix: u64,
}

impl Default for NoteItem {
    fn default() -> Self {
        Self {
            id: 0,
            text: String::new(),
            done: false,
            created_unix: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationHistoryItem {
    pub id: u64,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub time_label: String,
    pub timestamp_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrayAppSnapshot {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub status: String,
    pub active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickNote {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub updated_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReminderItem {
    pub id: u64,
    pub text: String,
    pub raw_input: String,
    pub due_unix: u64,
    pub due_label: String,
    pub completed: bool,
    pub triggered: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarEventItem {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub start_unix: u64,
    pub end_unix: u64,
    pub time_label: String,
    pub all_day: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentLaunchItem {
    pub label: String,
    pub target: String,
    pub kind: String,
    pub last_used_unix: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DockPinnedApp {
    pub id: String,
    pub name: String,
    pub target: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedWindowRect {
    pub title: String,
    pub exe: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowLayoutPreset {
    pub id: u64,
    pub name: String,
    pub monitor_count: u32,
    pub windows: Vec<SavedWindowRect>,
    pub launch_missing_apps: bool,
    pub saved_label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DockGroup {
    pub id: String,
    pub name: String,
    pub apps: Vec<DockPinnedApp>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PinnedWebSite {
    pub id: u64,
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TriggerKind {
    TimeRange,
    ActiveApp,
    MonitorCount,
}

impl Default for TriggerKind {
    fn default() -> Self {
        Self::ActiveApp
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileTrigger {
    pub id: u64,
    pub kind: TriggerKind,
    pub condition: String, // e.g. "09:00-17:00", "code.exe", or "2"
    pub profile_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeTelemetry {
    pub wifi_ssid: String,
    pub wifi_signal: u8,
    pub wifi_on: bool,
    pub bluetooth_on: bool,
    pub brightness_pct: u8,
    pub night_light_on: bool,
    pub volume_pct: u8,
    pub muted: bool,
    pub down_bps: u64,
    pub up_bps: u64,
    pub mic_active: bool,
    pub cam_active: bool,
    pub active_lyric: String,
    pub active_app_exe: String,
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_c_pct: f32,
    pub disk_c_free_gb: f32,
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub monitor_count: u32,
    pub top_apps: Vec<(String, f32)>,
    pub tray_apps: Vec<TrayAppSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenTimeStore {
    pub date_key: String,
    pub today_seconds: BTreeMap<String, u64>,
    pub total_seconds: BTreeMap<String, u64>,
    pub hourly_seconds: Vec<u32>,
}

impl Default for ScreenTimeStore {
    fn default() -> Self {
        Self {
            date_key: String::new(),
            today_seconds: BTreeMap::new(),
            total_seconds: BTreeMap::new(),
            hourly_seconds: vec![0; 24],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WaterLog {
    pub date_key: String,
    pub ml: u32,
    pub goal_ml: u32,
}

impl Default for WaterLog {
    fn default() -> Self {
        Self {
            date_key: String::new(),
            ml: 1200,
            goal_ml: 2000,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FinanceEntry {
    pub id: u64,
    pub is_income: bool,
    pub amount: f64,
    pub category: String,
    pub account: String,
    pub note: String,
    pub date_label: String,
    pub timestamp_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FinanceStore {
    pub currency_symbol: String,
    pub monthly_budget: f64,
    pub entries: Vec<FinanceEntry>,
}

impl Default for FinanceStore {
    fn default() -> Self {
        Self {
            currency_symbol: "$".to_string(),
            monthly_budget: 2500.0,
            entries: vec![
                FinanceEntry {
                    id: 1,
                    is_income: true,
                    amount: 3200.0,
                    category: "Salary".to_string(),
                    account: "Main space".to_string(),
                    note: "Monthly deposit".to_string(),
                    date_label: "Dec 15".to_string(),
                    timestamp_unix: 0,
                },
                FinanceEntry {
                    id: 2,
                    is_income: false,
                    amount: 14.50,
                    category: "Coffee".to_string(),
                    account: "Main space".to_string(),
                    note: "Espresso & pastry".to_string(),
                    date_label: "Today".to_string(),
                    timestamp_unix: 0,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LumoraUserData {
    pub schema_version: u32,
    pub settings: Settings,
    pub clipboard_items: Vec<ClipboardItem>,
    pub shelf_items: Vec<ShelfItem>,
    pub notes: Vec<NoteItem>,
    pub scratchpad_text: String,
    pub scratch_notes: Vec<QuickNote>,
    pub reminders: Vec<ReminderItem>,
    pub calendar_events: Vec<CalendarEventItem>,
    pub recent_launches: Vec<RecentLaunchItem>,
    pub notifications: Vec<NotificationHistoryItem>,
    pub window_layouts: Vec<WindowLayoutPreset>,
    pub dock_groups: Vec<DockGroup>,
    pub pinned_sites: Vec<PinnedWebSite>,
    pub profile_triggers: Vec<ProfileTrigger>,
    pub screen_time: ScreenTimeStore,
    pub water_log: WaterLog,
    pub finance: FinanceStore,
    pub custom_avatar_file: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for LumoraUserData {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            settings: Settings::default(),
            clipboard_items: Vec::new(),
            shelf_items: Vec::new(),
            notes: Vec::new(),
            scratchpad_text: String::new(),
            scratch_notes: Vec::new(),
            reminders: Vec::new(),
            calendar_events: Vec::new(),
            recent_launches: Vec::new(),
            notifications: Vec::new(),
            window_layouts: Vec::new(),
            dock_groups: Vec::new(),
            pinned_sites: vec![
                PinnedWebSite { id: 1, name: "YouTube".to_string(), url: "https://www.youtube.com".to_string() },
                PinnedWebSite { id: 2, name: "YT Music".to_string(), url: "https://music.youtube.com".to_string() },
                PinnedWebSite { id: 3, name: "Spotify".to_string(), url: "https://open.spotify.com".to_string() },
                PinnedWebSite { id: 4, name: "GitHub".to_string(), url: "https://github.com".to_string() },
            ],
            profile_triggers: Vec::new(),
            screen_time: ScreenTimeStore::default(),
            water_log: WaterLog::default(),
            finance: FinanceStore::default(),
            custom_avatar_file: None,
            extra: BTreeMap::new(),
        }
    }
}

impl LumoraUserData {
    pub fn sanitized(mut self) -> Self {
        self.schema_version = CURRENT_SCHEMA_VERSION;
        self.settings = self.settings.sanitized();
        if self.clipboard_items.len() > 80 {
            let pinned: Vec<ClipboardItem> =
                self.clipboard_items.iter().filter(|c| c.pinned).cloned().collect();
            let mut recent: Vec<ClipboardItem> =
                self.clipboard_items.iter().filter(|c| !c.pinned).cloned().collect();
            recent.truncate(80usize.saturating_sub(pinned.len()));
            self.clipboard_items = pinned;
            self.clipboard_items.extend(recent);
        }
        if self.shelf_items.len() > 40 {
            self.shelf_items.truncate(40);
        }
        if self.notes.len() > 40 {
            self.notes.truncate(40);
        }
        if self.scratch_notes.len() > 30 {
            self.scratch_notes.truncate(30);
        }
        if self.reminders.len() > 40 {
            self.reminders.truncate(40);
        }
        if self.calendar_events.len() > 32 {
            self.calendar_events.truncate(32);
        }
        if self.recent_launches.len() > 20 {
            self.recent_launches.truncate(20);
        }
        if self.notifications.len() > 30 {
            self.notifications.truncate(30);
        }
        self
    }
}
