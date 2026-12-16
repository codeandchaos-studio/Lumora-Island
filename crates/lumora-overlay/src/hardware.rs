use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use crate::state::GLOBAL_STATE;

pub fn set_system_volume_scalar(scalar: f32) {
    let target = scalar.clamp(0.0, 1.0);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(ep) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let _ = ep.SetMasterVolumeLevelScalar(target, std::ptr::null());
                }
            }
        }
        CoUninitialize();
    }
    let mut st = GLOBAL_STATE.lock().unwrap();
    st.volume.level = target;
}

pub fn step_system_volume(delta: f32) {
    let cur = GLOBAL_STATE.lock().unwrap().volume.level;
    set_system_volume_scalar(cur + delta);
}

pub fn toggle_system_mute() {
    let next = !GLOBAL_STATE.lock().unwrap().volume.muted;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(ep) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let _ = ep.SetMute(next, std::ptr::null());
                }
            }
        }
        CoUninitialize();
    }
    let mut st = GLOBAL_STATE.lock().unwrap();
    st.volume.muted = next;
    st.audio_muted = next;
}

pub fn set_brightness_pct(pct: u8) {
    let clamped = pct.clamp(5, 100);
    {
        let mut st = GLOBAL_STATE.lock().unwrap();
        st.brightness.level = clamped;
        st.brightness.until = Some(Instant::now() + Duration::from_millis(1600));
    }
    std::thread::spawn(move || {
        let script = format!(
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue) | ForEach-Object {{ $_.WmiSetBrightness(1, {clamped}) }}"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(0x0800_0000)
            .output();
    });
}

pub fn query_brightness_pct() -> Option<u8> {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty CurrentBrightness)",
        ])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    txt.parse::<u8>().ok().map(|v| v.clamp(0, 100))
}

pub fn query_radios() -> (bool, bool) {
    let mut wifi_on = true;
    let mut bt_on = false;
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        if let Ok(op) = Radio::GetRadiosAsync() {
            if let Ok(list) = op.get() {
                let count = list.Size().unwrap_or(0);
                for i in 0..count {
                    if let Ok(radio) = list.GetAt(i) {
                        let kind = radio.Kind().unwrap_or(RadioKind::Other);
                        let on = radio.State().map(|s| s == RadioState::On).unwrap_or(false);
                        if kind == RadioKind::WiFi {
                            wifi_on = on;
                        } else if kind == RadioKind::Bluetooth {
                            bt_on = on;
                        }
                    }
                }
            }
        }
        RoUninitialize();
    }
    (wifi_on, bt_on)
}

pub fn toggle_radio(is_bluetooth: bool) {
    std::thread::spawn(move || unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let target_kind = if is_bluetooth {
            RadioKind::Bluetooth
        } else {
            RadioKind::WiFi
        };
        let mut next_on = None;
        if let Ok(op) = Radio::GetRadiosAsync() {
            if let Ok(list) = op.get() {
                let count = list.Size().unwrap_or(0);
                for i in 0..count {
                    if let Ok(radio) = list.GetAt(i) {
                        if radio.Kind().unwrap_or(RadioKind::Other) == target_kind {
                            let cur = radio.State().map(|s| s == RadioState::On).unwrap_or(false);
                            let dest = if cur { RadioState::Off } else { RadioState::On };
                            let _ = radio.SetStateAsync(dest).and_then(|a| a.get());
                            next_on = Some(!cur);
                        }
                    }
                }
            }
        }
        RoUninitialize();
        if let Some(on) = next_on {
            let mut st = GLOBAL_STATE.lock().unwrap();
            if is_bluetooth {
                st.bluetooth_radio_on = on;
                st.bluetooth.until = Some(Instant::now() + Duration::from_millis(1600));
            } else {
                st.wifi_radio_on = on;
            }
        }
    });
}

pub fn is_night_light_enabled() -> bool {
    let subkey = "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate";
    if let Some(bytes) = read_reg_binary_hkcu(subkey, "Data") {
        // Windows 10/11 stores active flag at byte 18 (0x15 = On, 0x13 = Off)
        return bytes.get(18).copied() == Some(0x15);
    }
    false
}

pub fn toggle_night_light() {
    let next = !GLOBAL_STATE.lock().unwrap().night_light_on;
    GLOBAL_STATE.lock().unwrap().night_light_on = next;
    std::thread::spawn(move || {
        // Flip state byte in Windows Night Light CloudStore data cleanly if present
        let subkey = "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate";
        if let Some(mut data) = read_reg_binary_hkcu(subkey, "Data") {
            if data.len() > 24 {
                if next {
                    data.insert(18, 0x15);
                    if data.len() > 23 {
                        data.truncate(data.len().saturating_sub(1));
                    }
                    if data[18] != 0x15 {
                        data[18] = 0x15;
                    }
                } else {
                    data[18] = 0x13;
                }
                for b in data.iter_mut().take(18).skip(10) {
                    if *b < 0xFF {
                        *b = b.wrapping_add(1);
                        break;
                    }
                }
                let _ = write_reg_binary_hkcu(subkey, "Data", &data);
            }
        }
    });
}

fn read_reg_binary_hkcu(subkey: &str, value_name: &str) -> Option<Vec<u8>> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };

    let sk: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let vn: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sk.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut ty = REG_VALUE_TYPE::default();
        let mut len = 0u32;
        if RegQueryValueExW(hkey, PCWSTR(vn.as_ptr()), None, Some(&mut ty), None, Some(&mut len))
            .is_err()
            || len == 0
        {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(vn.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok { Some(buf) } else { None }
    }
}

fn write_reg_binary_hkcu(subkey: &str, value_name: &str, data: &[u8]) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, RegCloseKey, RegOpenKeyExW,
        RegSetValueExW,
    };

    let sk: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let vn: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sk.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let ok = RegSetValueExW(hkey, PCWSTR(vn.as_ptr()), 0, REG_BINARY, Some(data)).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}
