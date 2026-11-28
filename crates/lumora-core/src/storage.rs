use std::fs;
use std::path::PathBuf;

use crate::brand::{APP_DATA_DIR_NAME, PORTABLE_MARKER_NAME, SETTINGS_FILE_NAME, STARTUP_REG_VALUE};
use crate::ipc;
use crate::settings::Settings;

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

pub fn is_portable_mode() -> bool {
    if std::env::args().any(|a| a == "--portable") {
        return true;
    }
    if let Some(dir) = exe_dir() {
        if dir.join(PORTABLE_MARKER_NAME).exists() || dir.join(SETTINGS_FILE_NAME).exists() {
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

pub fn settings_path() -> PathBuf {
    settings_dir().join(SETTINGS_FILE_NAME)
}

pub fn load_settings() -> Settings {
    let path = settings_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<Settings>(&raw) {
            return parsed.sanitized();
        }
    }
    Settings::default()
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let dir = settings_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating settings directory: {e}"))?;

    let clean = settings.clone().sanitized();
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("Failed serializing settings: {e}"))?;

    let path = dir.join(SETTINGS_FILE_NAME);
    let tmp_path = dir.join("settings.json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format!("Failed writing settings: {e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp_path, &path).map_err(|e| format!("Failed replacing settings file: {e}"))?;

    ipc::signal_settings_changed();
    Ok(())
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
