use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use crate::brand::{
    APP_DATA_DIR_NAME, AVATARS_DIR_NAME, DATA_BACKUP_FILE_NAME, DATA_FILE_NAME,
    PORTABLE_MARKER_NAME, SCREENTIME_DIR_NAME, SETTINGS_FILE_NAME, SHELF_DIR_NAME,
    STARTUP_REG_VALUE,
};
use crate::data::{
    LumoraUserData, NotificationHistoryItem, QuickNote, RecentLaunchItem, ReminderItem,
    RuntimeTelemetry, ScreenTimeStore, WindowLayoutPreset,
};
use crate::ipc;
use crate::live_data::LiveWidgetsSnapshot;
use crate::settings::Settings;

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

pub fn is_store_packaged() -> bool {
    if option_env!("LUMORA_STORE_BUILD") == Some("1") {
        return true;
    }
    #[cfg(windows)]
    unsafe {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::{PCWSTR, s};
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

        type FnGetCurrentPackageFullName = unsafe extern "system" fn(*mut u32, *mut u16) -> i32;
        let mod_name: Vec<u16> = OsStr::new("kernel32.dll")
            .encode_wide()
            .chain(Some(0))
            .collect();
        if let Ok(hmod) = GetModuleHandleW(PCWSTR(mod_name.as_ptr())) {
            if let Some(proc) = GetProcAddress(hmod, s!("GetCurrentPackageFullName")) {
                let func: FnGetCurrentPackageFullName = std::mem::transmute(proc);
                let mut len: u32 = 0;
                let rc = func(&mut len, std::ptr::null_mut());
                // ERROR_INSUFFICIENT_BUFFER (122) or ERROR_SUCCESS (0) indicates MSIX container
                return rc == 122 || rc == 0;
            }
        }
    }
    false
}

pub fn is_portable_mode() -> bool {
    if is_store_packaged() {
        return false;
    }
    if std::env::args().any(|a| a == "--portable") {
        return true;
    }
    if let Some(dir) = exe_dir() {
        if dir.join(PORTABLE_MARKER_NAME).exists()
            || dir.join(DATA_FILE_NAME).exists()
            || dir.join(SETTINGS_FILE_NAME).exists()
        {
            return true;
        }
    }
    false
}

pub fn settings_dir() -> PathBuf {
    if is_portable_mode() {
        if let Some(dir) = exe_dir() {
            return dir;
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data).join(APP_DATA_DIR_NAME);
    }
    exe_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_path() -> PathBuf {
    settings_dir().join(DATA_FILE_NAME)
}

pub fn data_backup_path() -> PathBuf {
    settings_dir().join(DATA_BACKUP_FILE_NAME)
}

pub fn settings_path() -> PathBuf {
    data_path()
}

pub fn legacy_settings_path() -> PathBuf {
    settings_dir().join(SETTINGS_FILE_NAME)
}

pub fn avatars_dir() -> PathBuf {
    settings_dir().join(AVATARS_DIR_NAME)
}

pub fn shelf_dir() -> PathBuf {
    settings_dir().join(SHELF_DIR_NAME)
}

pub fn custom_avatar_path() -> PathBuf {
    avatars_dir().join("custom.png")
}

pub fn load_user_data_from_dir(dir: &PathBuf) -> LumoraUserData {
    let primary = dir.join(DATA_FILE_NAME);
    if let Ok(raw) = fs::read_to_string(&primary) {
        if let Ok(parsed) = serde_json::from_str::<LumoraUserData>(&raw) {
            return parsed.sanitized();
        }
    }

    let backup = dir.join(DATA_BACKUP_FILE_NAME);
    if let Ok(raw) = fs::read_to_string(&backup) {
        if let Ok(parsed) = serde_json::from_str::<LumoraUserData>(&raw) {
            return parsed.sanitized();
        }
    }

    let legacy = dir.join(SETTINGS_FILE_NAME);
    if let Ok(raw) = fs::read_to_string(&legacy) {
        if let Ok(legacy_settings) = serde_json::from_str::<Settings>(&raw) {
            let mut migrated = LumoraUserData::default();
            migrated.settings = legacy_settings;
            return migrated.sanitized();
        }
    }

    LumoraUserData::default()
}

pub fn save_user_data_to_dir(dir: &PathBuf, data: &LumoraUserData) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Failed creating data directory: {e}"))?;

    let clean = data.clone().sanitized();
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("Failed serializing data: {e}"))?;

    let primary = dir.join(DATA_FILE_NAME);
    let backup = dir.join(DATA_BACKUP_FILE_NAME);
    let tmp_path = dir.join("lumora_data.json.tmp");

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("Failed creating temp file: {e}"))?;
        f.write_all(json.as_bytes())
            .map_err(|e| format!("Failed writing data: {e}"))?;
        let _ = f.sync_all();
    }

    if primary.exists() {
        let _ = fs::copy(&primary, &backup);
        let _ = fs::remove_file(&primary);
    }
    fs::rename(&tmp_path, &primary).map_err(|e| format!("Failed replacing data file: {e}"))?;
    Ok(())
}

/// Ensures lumora_data.json exists for the active user without overwriting existing data.
pub fn ensure_user_data_initialized() -> Result<(), String> {
    let dir = settings_dir();
    let primary = dir.join(DATA_FILE_NAME);
    if primary.exists() {
        return Ok(());
    }
    let initial = load_user_data_from_dir(&dir);
    save_user_data_to_dir(&dir, &initial)
}

pub fn load_user_data() -> LumoraUserData {
    load_user_data_from_dir(&settings_dir())
}

pub fn save_user_data(data: &LumoraUserData) -> Result<(), String> {
    let dir = settings_dir();
    save_user_data_to_dir(&dir, data)?;
    ipc::signal_data_changed();
    ipc::signal_settings_changed();
    Ok(())
}

pub fn load_settings() -> Settings {
    load_user_data().settings
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let dir = settings_dir();
    let mut data = load_user_data_from_dir(&dir);
    data.settings = settings.clone();
    save_user_data_to_dir(&dir, &data)?;
    ipc::signal_settings_changed();
    ipc::signal_data_changed();
    Ok(())
}

pub fn save_custom_avatar_png(png_bytes: &[u8]) -> Result<String, String> {
    let dir = avatars_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating avatar folder: {e}"))?;
    let target = custom_avatar_path();
    fs::write(&target, png_bytes).map_err(|e| format!("Failed saving custom avatar: {e}"))?;

    let mut data = load_user_data();
    data.custom_avatar_file = Some("custom.png".to_string());
    data.settings.avatar_id = "custom".to_string();
    save_user_data(&data)?;
    Ok(target.to_string_lossy().to_string())
}

pub fn load_custom_avatar_png() -> Option<Vec<u8>> {
    fs::read(custom_avatar_path()).ok()
}

pub fn selective_clear(
    clear_clipboard: bool,
    clear_shelf: bool,
    clear_notes: bool,
    clear_screen_time: bool,
) -> Result<(), String> {
    let mut data = load_user_data();
    if clear_clipboard {
        data.clipboard_items.clear();
    }
    if clear_shelf {
        data.shelf_items.clear();
    }
    if clear_notes {
        data.notes.clear();
    }
    if clear_screen_time {
        data.screen_time.today_seconds.clear();
        data.screen_time.total_seconds.clear();
    }
    save_user_data(&data)
}

pub fn clear_clipboard(include_pinned: bool) -> Result<(), String> {
    let mut data = load_user_data();
    if include_pinned {
        data.clipboard_items.clear();
    } else {
        data.clipboard_items.retain(|c| c.pinned);
    }
    save_user_data(&data)
}

pub fn add_notification(item: NotificationHistoryItem) -> Result<(), String> {
    let mut data = load_user_data();
    data.notifications.insert(0, item);
    save_user_data(&data)
}

pub fn dismiss_notification(id: u64) -> Result<(), String> {
    let mut data = load_user_data();
    data.notifications.retain(|n| n.id != id);
    save_user_data(&data)
}

pub fn clear_notifications() -> Result<(), String> {
    let mut data = load_user_data();
    data.notifications.clear();
    save_user_data(&data)
}

pub fn add_reminder_item(item: ReminderItem) -> Result<(), String> {
    let mut data = load_user_data();
    data.reminders.insert(0, item);
    save_user_data(&data)
}

pub fn toggle_reminder(id: u64) -> Result<(), String> {
    let mut data = load_user_data();
    if let Some(r) = data.reminders.iter_mut().find(|r| r.id == id) {
        r.completed = !r.completed;
    }
    save_user_data(&data)
}

pub fn delete_reminder(id: u64) -> Result<(), String> {
    let mut data = load_user_data();
    data.reminders.retain(|r| r.id != id);
    save_user_data(&data)
}

pub fn save_scratchpad_text(text: &str) -> Result<(), String> {
    let mut data = load_user_data();
    data.scratchpad_text = text.to_string();
    save_user_data(&data)
}

pub fn add_quick_note(note: QuickNote) -> Result<(), String> {
    let mut data = load_user_data();
    data.scratch_notes.insert(0, note);
    save_user_data(&data)
}

pub fn delete_quick_note(id: u64) -> Result<(), String> {
    let mut data = load_user_data();
    data.scratch_notes.retain(|n| n.id != id);
    save_user_data(&data)
}

pub fn record_recent_launch(label: &str, target: &str, kind: &str, now_unix: u64) {
    let mut data = load_user_data();
    data.recent_launches.retain(|r| !r.target.eq_ignore_ascii_case(target));
    data.recent_launches.insert(
        0,
        RecentLaunchItem {
            label: label.to_string(),
            target: target.to_string(),
            kind: kind.to_string(),
            last_used_unix: now_unix,
        },
    );
    data.recent_launches.truncate(15);
    let _ = save_user_data(&data);
}

pub fn save_runtime_telemetry(rt: &RuntimeTelemetry) {
    let dir = settings_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("lumora_runtime.json");
    if let Ok(json) = serde_json::to_string(rt) {
        let _ = fs::write(path, json);
    }
}

pub fn load_runtime_telemetry() -> RuntimeTelemetry {
    let path = settings_dir().join("lumora_runtime.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<RuntimeTelemetry>(&raw) {
            return parsed;
        }
    }
    RuntimeTelemetry::default()
}

pub fn live_widgets_path() -> PathBuf {
    settings_dir().join("live_widgets.json")
}

pub fn screentime_dir() -> PathBuf {
    settings_dir().join(SCREENTIME_DIR_NAME)
}

pub fn save_live_widgets_snapshot(snap: &LiveWidgetsSnapshot) {
    let p = live_widgets_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(snap) {
        let _ = fs::write(p, json);
    }
}

pub fn load_live_widgets_snapshot() -> LiveWidgetsSnapshot {
    let p = live_widgets_path();
    if let Ok(raw) = fs::read_to_string(p) {
        if let Ok(s) = serde_json::from_str::<LiveWidgetsSnapshot>(&raw) {
            return s;
        }
    }
    LiveWidgetsSnapshot::default()
}

pub fn archive_screentime_day(store: &ScreenTimeStore) {
    if store.date_key.is_empty() {
        return;
    }
    let dir = screentime_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string_pretty(store) {
        let _ = fs::write(dir.join(format!("{}.json", store.date_key)), json);
    }
}

pub fn save_window_layout_preset(preset: WindowLayoutPreset) -> Result<(), String> {
    let mut d = load_user_data();
    d.window_layouts.retain(|w| !w.name.eq_ignore_ascii_case(&preset.name));
    d.window_layouts.insert(0, preset);
    if d.window_layouts.len() > 16 {
        d.window_layouts.truncate(16);
    }
    save_user_data(&d)
}

pub fn delete_window_layout_preset(id: u64) -> Result<(), String> {
    let mut d = load_user_data();
    d.window_layouts.retain(|w| w.id != id);
    save_user_data(&d)
}

#[cfg(windows)]
pub fn sync_startup_registry(enable: bool, overlay_exe_path: Option<&str>) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegSetValueExW,
    };

    let subkey: Vec<u16> = OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new(STARTUP_REG_VALUE)
        .encode_wide()
        .chain(Some(0))
        .collect();

    unsafe {
        let mut hkey = Default::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        );
        if status.is_err() {
            return Err("Unable to open Windows startup registry key".to_string());
        }

        let res = if enable {
            let exe = overlay_exe_path
                .map(|s| s.to_string())
                .or_else(|| {
                    exe_dir().map(|d| d.join("lumora-overlay.exe").to_string_lossy().to_string())
                })
                .unwrap_or_default();
            if exe.is_empty() {
                Ok(())
            } else {
                let quoted = format!("\"{}\"", exe);
                let data: Vec<u16> = OsStr::new(&quoted).encode_wide().chain(Some(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    data.as_ptr() as *const u8,
                    data.len() * std::mem::size_of::<u16>(),
                );
                let set_res = RegSetValueExW(
                    hkey,
                    PCWSTR(value_name.as_ptr()),
                    0,
                    REG_SZ,
                    Some(bytes),
                );
                if set_res.is_ok() {
                    Ok(())
                } else {
                    Err("Failed setting startup entry".to_string())
                }
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            Ok(())
        };

        let _ = RegCloseKey(hkey);
        res
    }
}

#[cfg(not(windows))]
pub fn sync_startup_registry(_enable: bool, _overlay_exe_path: Option<&str>) -> Result<(), String> {
    Ok(())
}
