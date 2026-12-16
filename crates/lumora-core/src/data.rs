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
    pub tray_apps: Vec<TrayAppSnapshot>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenTimeStore {
    pub date_key: String,
    pub today_seconds: BTreeMap<String, u64>,
    pub total_seconds: BTreeMap<String, u64>,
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
    pub screen_time: ScreenTimeStore,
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
            screen_time: ScreenTimeStore::default(),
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
