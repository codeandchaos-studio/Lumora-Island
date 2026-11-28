use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{FILETIME, HGLOBAL};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_QWORD, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW,
    RegQueryValueExW,
};
use windows::Win32::System::SystemInformation::{
    GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, SHQueryUserNotificationState,
};

use crate::state::GLOBAL_STATE;
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(system_poll_loop);
}

pub fn on_clipboard_changed() {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let mut kind = String::new();
        let mut preview = String::new();

        if IsClipboardFormatAvailable(13).is_ok() {
            // CF_UNICODETEXT
            if let Ok(h) = GetClipboardData(13) {
                let hmem = HGLOBAL(h.0);
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    let wide_ptr = ptr as *const u16;
                    let mut len = 0usize;
                    while len < 160 && *wide_ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(wide_ptr, len);
                    let raw = String::from_utf16_lossy(slice);
                    let clean = raw.replace(['\r', '\n', '\t'], " ").trim().to_string();
                    kind = if clean.starts_with("http://") || clean.starts_with("https://") {
                        "Link".to_string()
                    } else {
                        "Text".to_string()
                    };
                    preview = clean.chars().take(42).collect();
                    let _ = GlobalUnlock(hmem);
                }
            }
        } else if IsClipboardFormatAvailable(2).is_ok() {
            kind = "Image".to_string();
            preview = "Bitmap copied".to_string();
        } else if IsClipboardFormatAvailable(15).is_ok() {
            kind = "Files".to_string();
            preview = "Files copied".to_string();
        }

        let _ = CloseClipboard();

        if !kind.is_empty() {
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.clipboard.kind_label = kind;
            st.clipboard.preview = preview;
            st.clipboard.until = Some(Instant::now() + Duration::from_millis(2400));
        }
    }
}

fn system_poll_loop() {
    let mut prev_ac: Option<u8> = None;
    let mut warned_low = false;
    let mut prev_dnd: Option<bool> = None;
    let mut prev_idle = 0u64;
    let mut prev_kern = 0u64;
    let mut prev_user = 0u64;
    let mut prev_net: Option<(u64, u64, Instant)> = None;

    while !should_stop() {
        // 1. Battery
        unsafe {
            let mut sps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut sps).is_ok() {
                let pct = if sps.BatteryLifePercent <= 100 {
                    sps.BatteryLifePercent
                } else {
                    100
                };
                let charging = sps.ACLineStatus == 1;
                let saver = (sps.SystemStatusFlag & 1) != 0;
                let trigger_ac = prev_ac.map(|p| p != sps.ACLineStatus).unwrap_or(false)
                    && sps.BatteryFlag != 128;
                let trigger_low = !charging && pct <= 20 && !warned_low && sps.BatteryFlag != 128;
                if trigger_low {
                    warned_low = true;
                } else if pct > 25 || charging {
                    warned_low = false;
                }
                prev_ac = Some(sps.ACLineStatus);

                let mut st = GLOBAL_STATE.lock().unwrap();
                st.battery.percent = pct;
                st.battery.charging = charging;
                st.battery.saver = saver;
                if trigger_ac || trigger_low {
                    st.battery.until = Some(Instant::now() + Duration::from_millis(2800));
                }
            }
        }

        // 2. Privacy dots (Mic / Camera ConsentStore)
        let mic_active = is_capability_active("microphone");
        let cam_active = is_capability_active("webcam");

        // 3. Do Not Disturb / Quiet Time
        let dnd_active = unsafe {
            SHQueryUserNotificationState()
                .map(|s| s == QUNS_BUSY || s == QUNS_PRESENTATION_MODE || s == QUNS_QUIET_TIME)
                .unwrap_or(false)
        };
        let dnd_changed = prev_dnd.map(|p| p != dnd_active).unwrap_or(false);
        prev_dnd = Some(dnd_active);

        // 4. CPU, RAM, Network
        let cpu_pct = unsafe {
            let (mut idle_ft, mut kern_ft, mut user_ft) =
                (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle_ft), Some(&mut kern_ft), Some(&mut user_ft)).is_ok() {
                let idle = ((idle_ft.dwHighDateTime as u64) << 32) | idle_ft.dwLowDateTime as u64;
                let kern = ((kern_ft.dwHighDateTime as u64) << 32) | kern_ft.dwLowDateTime as u64;
                let user = ((user_ft.dwHighDateTime as u64) << 32) | user_ft.dwLowDateTime as u64;
                let d_idle = idle.saturating_sub(prev_idle);
                let d_tot = kern.saturating_sub(prev_kern) + user.saturating_sub(prev_user);
                prev_idle = idle;
                prev_kern = kern;
                prev_user = user;
                if d_tot > 0 {
                    (((d_tot.saturating_sub(d_idle)) as f32 / d_tot as f32) * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                }
            } else {
                0.0
            }
        };

        let (ram_pct, ram_used_gb, ram_total_gb) = unsafe {
            let mut ms = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut ms).is_ok() {
                let tot = ms.ullTotalPhys as f32 / (1024.0 * 1024.0 * 1024.0);
                let used = (ms.ullTotalPhys - ms.ullAvailPhys) as f32 / (1024.0 * 1024.0 * 1024.0);
                (ms.dwMemoryLoad as f32, used, tot)
            } else {
                (0.0, 0.0, 0.0)
            }
        };

        let (down_kbps, up_kbps) = unsafe {
            let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            let mut rx = 0u64;
            let mut tx = 0u64;
            if GetIfTable2(&mut table_ptr).is_ok() && !table_ptr.is_null() {
                let count = (*table_ptr).NumEntries as usize;
                let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
                for r in rows {
                    if r.OperStatus.0 == 1 && r.Type != 24 {
                        rx = rx.saturating_add(r.InOctets);
                        tx = tx.saturating_add(r.OutOctets);
                    }
                }
                FreeMibTable(table_ptr.cast());
            }
            let now = Instant::now();
            let rates = if let Some((prx, ptx, pt)) = prev_net {
                let secs = (now - pt).as_secs_f32().max(0.2);
                (
                    rx.saturating_sub(prx) as f32 / 1024.0 / secs,
                    tx.saturating_sub(ptx) as f32 / 1024.0 / secs,
                )
            } else {
                (0.0, 0.0)
            };
            prev_net = Some((rx, tx, now));
            rates
        };

        {
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.privacy.mic_active = mic_active;
            st.privacy.cam_active = cam_active;
            st.dnd.enabled = dnd_active;
            if dnd_changed {
                st.dnd.until = Some(Instant::now() + Duration::from_millis(2000));
            }
            st.hardware.cpu_percent = cpu_pct;
            st.hardware.ram_percent = ram_pct;
            st.hardware.ram_used_gb = ram_used_gb;
            st.hardware.ram_total_gb = ram_total_gb;
            st.hardware.net_down_kbps = down_kbps;
            st.hardware.net_up_kbps = up_kbps;
        }

        std::thread::sleep(Duration::from_millis(700));
    }
}

fn is_capability_active(cap: &str) -> bool {
    let base = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
        cap
    );
    check_consent_key_active(&base, 0)
}

fn check_consent_key_active(path: &str, depth: u8) -> bool {
    if depth > 2 {
        return false;
    }
    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }

        let val_name: Vec<u16> = OsStr::new("LastUsedTimeStop").encode_wide().chain(Some(0)).collect();
        let start_name: Vec<u16> = OsStr::new("LastUsedTimeStart").encode_wide().chain(Some(0)).collect();
        let mut stop_val = 1u64;
        let mut start_val = 0u64;
        let mut ty = REG_QWORD;
        let mut sz = 8u32;
        let has_stop = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut ty),
            Some((&mut stop_val as *mut u64).cast()),
            Some(&mut sz),
        )
        .is_ok();
        let mut sz2 = 8u32;
        let has_start = RegQueryValueExW(
            hkey,
            PCWSTR(start_name.as_ptr()),
            None,
            Some(&mut ty),
            Some((&mut start_val as *mut u64).cast()),
            Some(&mut sz2),
        )
        .is_ok();

        if has_stop && has_start && stop_val == 0 && start_val > 0 {
            let _ = RegCloseKey(hkey);
            return true;
        }

        let mut idx = 0u32;
        let mut found = false;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            if RegEnumKeyExW(
                hkey,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            let sub = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let next = format!("{}\\{}", path, sub);
            if check_consent_key_active(&next, depth + 1) {
                found = true;
                break;
            }
            idx += 1;
        }

        let _ = RegCloseKey(hkey);
        found
    }
}
