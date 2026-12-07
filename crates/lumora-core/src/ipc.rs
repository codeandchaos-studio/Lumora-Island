use crate::brand::{
    CONTROL_WAKE_EVENT_NAME, DATA_CHANGED_EVENT_NAME, SETTINGS_EVENT_NAME,
    TOGGLE_VISIBILITY_EVENT_NAME,
};

#[cfg(windows)]
fn pulse_named_event(name: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{CreateEventW, SetEvent};

    let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
    unsafe {
        if let Ok(handle) = CreateEventW(None, false, false, PCWSTR(wide.as_ptr())) {
            let _ = SetEvent(handle);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
fn pulse_named_event(_name: &str) {}

pub fn signal_settings_changed() {
    pulse_named_event(SETTINGS_EVENT_NAME);
}

pub fn signal_data_changed() {
    pulse_named_event(DATA_CHANGED_EVENT_NAME);
}

pub fn signal_control_wake() {
    pulse_named_event(CONTROL_WAKE_EVENT_NAME);
}

pub fn signal_toggle_visibility() {
    pulse_named_event(TOGGLE_VISIBILITY_EVENT_NAME);
}

#[cfg(windows)]
pub fn is_overlay_running() -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, MUTEX_ALL_ACCESS};

    let wide: Vec<u16> = OsStr::new(crate::brand::OVERLAY_MUTEX_NAME)
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        if let Ok(handle) = OpenMutexW(MUTEX_ALL_ACCESS, false, PCWSTR(wide.as_ptr())) {
            let _ = CloseHandle(handle);
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_overlay_running() -> bool {
    false
}
