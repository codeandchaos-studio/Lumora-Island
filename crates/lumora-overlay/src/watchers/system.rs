use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{ClipboardItem, RuntimeTelemetry, TrayAppSnapshot, TriggerKind, live_data, storage};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, FILETIME, HGLOBAL, HWND, LPARAM};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    eCapture, eConsole,
};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_QWORD, RegCloseKey, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::SystemInformation::{
    GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    IsZoomed,
};

use crate::state::{GLOBAL_STATE, SPARKLINE_SAMPLES};
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(system_poll_loop);
    std::thread::spawn(live_widgets_poll_loop);
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(
        lp_directory_name: *const u16,
        lp_free_bytes_available_to_caller: *mut u64,
        lp_total_number_of_bytes: *mut u64,
        lp_total_number_of_free_bytes: *mut u64,
    ) -> i32;
}

fn query_disk_c_usage() -> (f32, f32) {
    #[cfg(windows)]
    unsafe {
        let root: Vec<u16> = OsStr::new("C:\\").encode_wide().chain(Some(0)).collect();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        if GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) != 0 && total > 0 {
            let free_gb = avail as f32 / (1024.0 * 1024.0 * 1024.0);
            let used_pct = ((total.saturating_sub(avail)) as f32 / total as f32) * 100.0;
            return (used_pct.clamp(0.0, 100.0), free_gb);
        }
    }
    (0.0, 0.0)
}

fn live_widgets_poll_loop() {
    std::thread::sleep(Duration::from_secs(2));
    let mut last_full = Instant::now() - Duration::from_secs(600);
    let mut last_sig = String::new();
    let mut snap = storage::load_live_widgets_snapshot();
    loop {
        if should_stop() {
            break;
        }
        live_data::read_local_ai_cli_usage(&mut snap);
        let s = storage::load_settings();
        let sig = format!(
            "{}|{}|{}|{}|{}|{}",
            s.weather_city, s.weather_lat, s.weather_lon, s.currency_base, s.currency_target, s.github_username
        );
        if sig != last_sig || last_full.elapsed() >= Duration::from_secs(120) {
            last_sig = sig;
            last_full = Instant::now();
            live_data::refresh_weather(&s.weather_city, s.weather_lat, s.weather_lon, &mut snap);
            live_data::refresh_markets(&s.currency_base, &s.currency_target, &mut snap);
            live_data::refresh_public_profiles(&s.github_username, &s.leetcode_username, &mut snap);
            snap.updated_unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            storage::save_live_widgets_snapshot(&snap);
            lumora_core::ipc::signal_data_changed();
        } else {
            storage::save_live_widgets_snapshot(&snap);
        }
        for _ in 0..2 {
            if should_stop() {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

fn is_clipboard_excluded() -> bool {
    unsafe {
        let can_hist_w: Vec<u16> = OsStr::new("CanIncludeInClipboardHistory")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let excl_w: Vec<u16> = OsStr::new("ExcludeClipboardContentFromMonitorProcessing")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let fmt_excl = RegisterClipboardFormatW(PCWSTR(excl_w.as_ptr()));
        if fmt_excl != 0 && IsClipboardFormatAvailable(fmt_excl).is_ok() {
            return true;
        }
        let fmt_hist = RegisterClipboardFormatW(PCWSTR(can_hist_w.as_ptr()));
        if fmt_hist != 0 && IsClipboardFormatAvailable(fmt_hist).is_ok() {
            if let Ok(h) = GetClipboardData(fmt_hist) {
                let hmem = HGLOBAL(h.0);
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    let allow = *(ptr as *const u32);
                    let _ = GlobalUnlock(hmem);
                    if allow == 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn on_clipboard_changed() {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        if is_clipboard_excluded() {
            let _ = CloseClipboard();
            return;
        }

        let mut kind = String::new();
        let mut preview = String::new();
        let mut full_text = String::new();

        if IsClipboardFormatAvailable(13).is_ok() {
            if let Ok(h) = GetClipboardData(13) {
                let hmem = HGLOBAL(h.0);
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    let wide_ptr = ptr as *const u16;
                    let mut len = 0usize;
                    while len < 4000 && *wide_ptr.add(len) != 0 {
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
                    full_text = clean.clone();
                    preview = clean.chars().take(42).collect();
                    let _ = GlobalUnlock(hmem);
                }
            }
        } else if IsClipboardFormatAvailable(2).is_ok() {
            kind = "Image".to_string();
            preview = "Bitmap copied".to_string();
            full_text = "Screenshot / Bitmap copied".to_string();
        } else if IsClipboardFormatAvailable(15).is_ok() {
            kind = "Files".to_string();
            preview = "Files copied".to_string();
            full_text = "Files copied from Explorer".to_string();
        }

        let _ = CloseClipboard();

        if !kind.is_empty() && !full_text.is_empty() {
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let mut data = storage::load_user_data();
            let dup = data
                .clipboard_items
                .first()
                .map(|c| c.text == full_text)
                .unwrap_or(false);
            if !dup {
                let next_id = now_unix * 1000 + (data.clipboard_items.len() as u64 % 999);
                data.clipboard_items.insert(
                    0,
                    ClipboardItem {
                        id: next_id,
                        text: full_text,
                        kind: kind.clone(),
                        pinned: false,
                        timestamp_unix: now_unix,
                    },
                );
                // Keep pinned items first
                data.clipboard_items.sort_by_key(|c| !c.pinned);
                let _ = storage::save_user_data(&data);
            }

            let mut st = GLOBAL_STATE.lock().unwrap();
            st.clipboard.kind_label = kind;
            st.clipboard.preview = preview;
            st.clipboard.until = Some(Instant::now() + Duration::from_millis(2400));
        }
    }
}

fn foreground_app_label() -> Option<String> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return None;
        };
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc_h,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc_h);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = full.rsplit('\\').next().unwrap_or(&full);
        let exe_lower = exe.to_ascii_lowercase();
        let friendly = match exe_lower.as_str() {
            "code.exe" => "VS Code",
            "chrome.exe" => "Chrome",
            "msedge.exe" => "Edge",
            "firefox.exe" => "Firefox",
            "explorer.exe" => "Explorer",
            "windowsterminal.exe" | "wt.exe" => "Terminal",
            "spotify.exe" => "Spotify",
            "discord.exe" => "Discord",
            "slack.exe" => "Slack",
            "ms-teams.exe" | "teams.exe" => "Teams",
            "zoom.exe" => "Zoom",
            other => other.trim_end_matches(".exe"),
        };
        Some(friendly.to_string())
    }
}

fn system_poll_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut prev_ac: Option<u8> = None;
    let mut warned_low = false;
    let mut prev_dnd: Option<bool> = None;
    let mut prev_idle = 0u64;
    let mut prev_kern = 0u64;
    let mut prev_user = 0u64;
    let mut prev_net: Option<(u64, u64, Instant)> = None;
    let mut last_screen_flush = Instant::now();
    let mut pending_app_secs: BTreeMap<String, u64> = BTreeMap::new();
    let mut tick_count: u64 = 0;
    let mut cached_wifi = (String::new(), 0u8);
    let mut cached_tray = discover_tray_apps();

    while !should_stop() {
        tick_count += 1;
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

        // 2. Privacy dots (HKCU + HKLM ConsentStore + live WASAPI Audio Capture)
        let mic_active = is_capability_active("microphone") || is_wasapi_mic_in_use();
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

        if tick_count % 10 == 1 {
            cached_wifi = query_wifi_status();
            let (wifi_on, bt_on) = crate::hardware::query_radios();
            let nl = crate::hardware::is_night_light_enabled();
            let br_opt = if tick_count == 1 || tick_count % 30 == 1 {
                crate::hardware::query_brightness_pct()
            } else {
                None
            };
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.wifi_radio_on = wifi_on;
            st.bluetooth_radio_on = bt_on;
            st.night_light_on = nl;
            if let Some(b) = br_opt {
                st.brightness.level = b;
            }
        }
        if tick_count % 4 == 0 {
            cached_tray = discover_tray_apps();
        }
        let max_fg = unsafe {
            let fg_w = GetForegroundWindow();
            !fg_w.0.is_null() && IsZoomed(fg_w).as_bool()
        };

        let (disk_c_pct, disk_c_free_gb) = if tick_count % 15 == 1 {
            query_disk_c_usage()
        } else {
            let cached = storage::load_runtime_telemetry();
            (cached.disk_c_pct, cached.disk_c_free_gb)
        };
        let active_app = foreground_app_label().unwrap_or_default();
        let monitor_count = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CMONITORS,
            )
            .max(1) as u32
        };

        let rt_snapshot = {
            let mut st = GLOBAL_STATE.lock().unwrap();
            if st.privacy.mic_active != mic_active || st.privacy.cam_active != cam_active || st.is_maximized_window != max_fg || dnd_changed {
                crate::state::bump_overlay_dirty();
            }
            st.privacy.mic_active = mic_active;
            st.privacy.cam_active = cam_active;
            st.is_maximized_window = max_fg;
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
            st.hardware.wifi_ssid = cached_wifi.0.clone();
            st.hardware.wifi_signal = cached_wifi.1;
            st.tray_apps = cached_tray.clone();
            if st.hardware.cpu_history.len() >= SPARKLINE_SAMPLES {
                st.hardware.cpu_history.remove(0);
            }
            st.hardware.cpu_history.push(cpu_pct);
            if st.hardware.ram_history.len() >= SPARKLINE_SAMPLES {
                st.hardware.ram_history.remove(0);
            }
            st.hardware.ram_history.push(ram_pct);
            let bat_pct = st.battery.percent;
            let bat_chg = st.battery.charging;
            RuntimeTelemetry {
                wifi_ssid: cached_wifi.0.clone(),
                wifi_signal: cached_wifi.1,
                wifi_on: st.wifi_radio_on,
                bluetooth_on: st.bluetooth_radio_on,
                brightness_pct: st.brightness.level,
                night_light_on: st.night_light_on,
                volume_pct: (st.volume.level * 100.0).round() as u8,
                muted: st.volume.muted,
                down_bps: (down_kbps * 1024.0) as u64,
                up_bps: (up_kbps * 1024.0) as u64,
                mic_active,
                cam_active,
                active_lyric: st.active_lyric.clone(),
                active_app_exe: active_app.clone(),
                cpu_pct,
                ram_pct,
                ram_used_gb,
                ram_total_gb,
                disk_c_pct,
                disk_c_free_gb,
                battery_pct: bat_pct,
                battery_charging: bat_chg,
                monitor_count,
                top_apps: vec![(active_app.clone(), cpu_pct.min(100.0))],
                tray_apps: cached_tray.clone(),
            }
        };

        if tick_count % 3 == 0 {
            storage::save_runtime_telemetry(&rt_snapshot);
        }

        // 5. Screen time accumulator + Hourly Day Timeline + Auto Profile / Sunset / Resource Triggers
        if tick_count % 2 == 0 {
            if !active_app.is_empty() {
                *pending_app_secs.entry(active_app.clone()).or_insert(0) += 1;
            }
            if last_screen_flush.elapsed() >= Duration::from_secs(20) && !pending_app_secs.is_empty() {
                last_screen_flush = Instant::now();
                let (today_key, cur_hour) = unsafe {
                    let st_tm = windows::Win32::System::SystemInformation::GetLocalTime();
                    (
                        format!("{:04}-{:02}-{:02}", st_tm.wYear, st_tm.wMonth, st_tm.wDay),
                        (st_tm.wHour as usize).min(23),
                    )
                };
                let mut data = storage::load_user_data();
                if data.settings.screen_time_enabled {
                    if data.screen_time.date_key != today_key {
                        storage::archive_screentime_day(&data.screen_time);
                        data.screen_time.date_key = today_key;
                        data.screen_time.today_seconds.clear();
                        data.screen_time.hourly_seconds = vec![0; 24];
                    }
                    if data.screen_time.hourly_seconds.len() != 24 {
                        data.screen_time.hourly_seconds.resize(24, 0);
                    }
                    let mut total_delta = 0u32;
                    for (app, secs) in std::mem::take(&mut pending_app_secs) {
                        total_delta = total_delta.saturating_add(secs as u32);
                        *data.screen_time.today_seconds.entry(app.clone()).or_insert(0) += secs;
                        *data.screen_time.total_seconds.entry(app).or_insert(0) += secs;
                    }
                    data.screen_time.hourly_seconds[cur_hour] =
                        data.screen_time.hourly_seconds[cur_hour].saturating_add(total_delta);
                    storage::archive_screentime_day(&data.screen_time);
                    let _ = storage::save_user_data(&data);
                } else {
                    pending_app_secs.clear();
                }

                // Evaluate Auto-Sunset & Auto-Switching Profile Triggers
                let mut changed_settings = false;
                if data.settings.auto_sunset_theme {
                    let want_light = cur_hour >= 7 && cur_hour < 18;
                    let target_theme = if want_light { "porcelain" } else { "lumora-obsidian" };
                    if data.settings.theme_preset != target_theme {
                        data.settings.apply_theme_preset(target_theme);
                        changed_settings = true;
                    }
                }
                for trig in &data.profile_triggers {
                    if !trig.enabled {
                        continue;
                    }
                    let matched = match trig.kind {
                        TriggerKind::ActiveApp => !active_app.is_empty() && active_app.to_ascii_lowercase().contains(&trig.condition.to_ascii_lowercase()),
                        TriggerKind::MonitorCount => trig.condition.trim().parse::<u32>().map(|m| m == monitor_count).unwrap_or(false),
                        TriggerKind::TimeRange => {
                            if let Some((a, b)) = trig.condition.split_once('-') {
                                let ha = a.split(':').next().and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(99);
                                let hb = b.split(':').next().and_then(|x| x.trim().parse::<usize>().ok()).unwrap_or(99);
                                cur_hour >= ha && cur_hour < hb
                            } else { false }
                        }
                    };
                    if matched && data.settings.active_profile != trig.profile_id {
                        if let Some(prof) = lumora_core::widgets::find_profile(&trig.profile_id) {
                            data.settings.active_profile = prof.id.to_string();
                            data.settings.notch_bento_widgets = prof.bento_widgets.iter().map(|s| s.to_string()).collect();
                            changed_settings = true;
                        }
                        break;
                    }
                }
                if changed_settings {
                    let _ = storage::save_settings(&data.settings);
                }
                if data.settings.storage_alert_pct > 0 && disk_c_pct >= data.settings.storage_alert_pct as f32 && tick_count % 300 == 0 {
                    crate::desktop_tools::push_lumora_toast(
                        "Storage Alert",
                        &format!("Drive C: is {:.0}% full ({:.1} GB free)", disk_c_pct, disk_c_free_gb),
                    );
                }
            }
        }

        std::thread::sleep(Duration::from_millis(1500));
    }
    unsafe {
        CoUninitialize();
    }
}

fn is_wasapi_mic_in_use() -> bool {
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return false;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) else {
            return false;
        };
        let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return false;
        };
        let Ok(sessions) = mgr.GetSessionEnumerator() else {
            return false;
        };
        let count = sessions.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(ctl) = sessions.GetSession(i) {
                if let Ok(state) = ctl.GetState() {
                    if state == AudioSessionStateActive {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn is_capability_active(cap: &str) -> bool {
    let base = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
        cap
    );
    check_consent_key_active(HKEY_CURRENT_USER, &base, 0)
        || check_consent_key_active(HKEY_LOCAL_MACHINE, &base, 0)
}

fn check_consent_key_active(root: HKEY, path: &str, depth: u8) -> bool {
    if depth > 4 {
        return false;
    }
    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(wide.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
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
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            let sub = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let next = format!("{}\\{}", path, sub);
            if check_consent_key_active(root, &next, depth + 1) {
                found = true;
                break;
            }
            idx += 1;
        }

        let _ = RegCloseKey(hkey);
        found
    }
}

fn query_wifi_status() -> (String, u8) {
    let out = std::process::Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(0x0800_0000)
        .output();
    let Ok(out) = out else {
        return ("Ethernet / Offline".to_string(), 0);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut ssid = String::new();
    let mut sig = 0u8;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("SSID") && !trimmed.starts_with("SSID name") {
            if let Some((_, v)) = trimmed.split_once(':') {
                let s = v.trim();
                if !s.is_empty() {
                    ssid = s.to_string();
                }
            }
        } else if trimmed.starts_with("Signal") {
            if let Some((_, v)) = trimmed.split_once(':') {
                let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(n) = digits.parse::<u8>() {
                    sig = n.min(100);
                }
            }
        }
    }
    if ssid.is_empty() {
        ("Wired / No Wi-Fi".to_string(), 0)
    } else {
        (ssid, sig)
    }
}

fn discover_tray_apps() -> Vec<TrayAppSnapshot> {
    let mut map: BTreeMap<String, TrayAppSnapshot> = BTreeMap::new();
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let map = &mut *(lparam.0 as *mut BTreeMap<String, TrayAppSnapshot>);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return BOOL(1);
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc_h,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc_h);
        if !ok || len == 0 {
            return BOOL(1);
        }
        let exe_path = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = exe_path.rsplit('\\').next().unwrap_or(&exe_path);
        let path_lower = exe_path.to_ascii_lowercase();
        if path_lower.contains("\\windows\\systemapps\\")
            || path_lower.contains("\\driverstore\\")
            || path_lower.contains("\\windowsapps\\")
            || path_lower.contains("\\asus\\")
        {
            return BOOL(1);
        }
        let lower = exe.to_ascii_lowercase();
        if lower.contains("lumora") || matches!(
            lower.as_str(),
            "svchost.exe"
                | "csrss.exe"
                | "dwm.exe"
                | "explorer.exe"
                | "runtimebroker.exe"
                | "searchhost.exe"
                | "startmenuexperiencehost.exe"
                | "textinputhost.exe"
                | "applicationframehost.exe"
        ) {
            return BOOL(1);
        }

        let label = match lower.as_str() {
            "discord.exe" => "Discord",
            "whatsapp.exe" => "WhatsApp",
            "onedrive.exe" => "OneDrive",
            "nvcontainer.exe" | "nvidia overlay.exe" | "nvcplui.exe" => "NVIDIA",
            "sechealthui.exe" | "securityhealthsystray.exe" => "Security",
            "spotify.exe" => "Spotify",
            "telegram.exe" => "Telegram",
            "steam.exe" => "Steam",
            "chrome.exe" => "Chrome",
            "msedge.exe" => "Edge",
            "code.exe" => "VS Code",
            "slack.exe" => "Slack",
            "teams.exe" | "ms-teams.exe" => "Teams",
            _ => {
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let mut tbuf = [0u16; 64];
                let tlen = GetWindowTextW(hwnd, &mut tbuf);
                if tlen <= 0 {
                    return BOOL(1);
                }
                exe.trim_end_matches(".exe")
            }
        };

        let label_owned = label.to_string();
        let key = label_owned.to_ascii_lowercase();
        map.entry(key.clone()).or_insert_with(|| TrayAppSnapshot {
            id: key,
            name: label_owned,
            exe_path,
            status: "Running".to_string(),
            active: true,
        });
        BOOL(1)
    }

    unsafe {
        let ptr = &mut map as *mut BTreeMap<String, TrayAppSnapshot>;
        let _ = EnumWindows(Some(enum_proc), LPARAM(ptr as isize));
    }
    map.into_values().take(14).collect()
}
