use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{NotificationHistoryItem, storage};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextW, IsWindowVisible,
};

use crate::state::GLOBAL_STATE;
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(winrt_notifications_loop);
    std::thread::spawn(uia_toast_loop);
}

fn push_notification(app_name: String, title: String, body: String) {
    let clean_app = if app_name.trim().is_empty() {
        "Windows".to_string()
    } else {
        app_name.trim().to_string()
    };
    let clean_title = title.trim().to_string();
    let clean_body = body.trim().to_string();
    if clean_title.is_empty() && clean_body.is_empty() {
        return;
    }

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let tm = unsafe { GetLocalTime() };
    let h12 = match tm.wHour % 12 {
        0 => 12,
        v => v,
    };
    let ampm = if tm.wHour >= 12 { "PM" } else { "AM" };
    let time_label = format!("{}:{:02} {}", h12, tm.wMinute, ampm);

    let item = NotificationHistoryItem {
        id: now_unix.saturating_mul(1000).saturating_add(tm.wMilliseconds as u64),
        app_name: clean_app.clone(),
        title: clean_title.clone(),
        body: clean_body.clone(),
        time_label,
        timestamp_unix: now_unix,
    };

    {
        let mut st = GLOBAL_STATE.lock().unwrap();
        st.notification.app_name = clean_app;
        st.notification.title = clean_title;
        st.notification.body = clean_body;
        st.notification.until = Some(Instant::now() + Duration::from_millis(4200));
    }
    let _ = storage::add_notification(item);
}

fn winrt_notifications_loop() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let Ok(listener) = UserNotificationListener::Current() else {
        unsafe { RoUninitialize() };
        return;
    };
    let Ok(status) = listener.RequestAccessAsync().and_then(|a| a.get()) else {
        unsafe { RoUninitialize() };
        return;
    };
    if status != UserNotificationListenerAccessStatus::Allowed {
        unsafe { RoUninitialize() };
        return;
    }

    let mut seen_ids: HashSet<u32> = HashSet::new();
    let mut initialized = false;

    while !should_stop() {
        if let Ok(op) = listener.GetNotificationsAsync(NotificationKinds::Toast) {
            if let Ok(list) = op.get() {
                let count = list.Size().unwrap_or(0);
                for i in 0..count {
                    if let Ok(notif) = list.GetAt(i) {
                        let id = notif.Id().unwrap_or(0);
                        if seen_ids.insert(id) && initialized {
                            let app_name = notif
                                .AppInfo()
                                .and_then(|a| a.DisplayInfo())
                                .and_then(|d| d.DisplayName())
                                .map(|h| h.to_string())
                                .unwrap_or_else(|_| "Notification".to_string());

                            let mut title = String::new();
                            let mut body = String::new();
                            if let Ok(visual) = notif.Notification().and_then(|n| n.Visual()) {
                                if let Ok(tmpl) = KnownNotificationBindings::ToastGeneric() {
                                    if let Ok(binding) = visual.GetBinding(&tmpl) {
                                        if let Ok(texts) = binding.GetTextElements() {
                                            if texts.Size().unwrap_or(0) > 0 {
                                                title = texts
                                                    .GetAt(0)
                                                    .and_then(|t| t.Text())
                                                    .map(|h| h.to_string())
                                                    .unwrap_or_default();
                                            }
                                            if texts.Size().unwrap_or(0) > 1 {
                                                body = texts
                                                    .GetAt(1)
                                                    .and_then(|t| t.Text())
                                                    .map(|h| h.to_string())
                                                    .unwrap_or_default();
                                            }
                                        }
                                    }
                                }
                            }
                            push_notification(app_name, title, body);
                        }
                    }
                }
                initialized = true;
            }
        }
        std::thread::sleep(Duration::from_millis(900));
    }

    unsafe { RoUninitialize() };
}

/// Captures standard Windows 10/11 toast banners via UI Automation for unpackaged desktop builds.
fn uia_toast_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let uia: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
    let Some(uia) = uia else {
        unsafe { CoUninitialize() };
        return;
    };

    let mut last_sig = String::new();
    let mut last_at = Instant::now() - Duration::from_secs(10);

    while !should_stop() {
        let toast_hwnd = find_active_toast_hwnd();
        if let Some(hwnd) = toast_hwnd {
            if let Some((app, title, body)) = extract_toast_texts(&uia, hwnd) {
                let sig = format!("{}|{}|{}", app, title, body);
                if sig != last_sig || last_at.elapsed() >= Duration::from_secs(6) {
                    last_sig = sig;
                    last_at = Instant::now();
                    push_notification(app, title, body);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(450));
    }

    unsafe { CoUninitialize() };
}

fn find_active_toast_hwnd() -> Option<HWND> {
    let mut found: HWND = HWND::default();
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cls) as usize;
        let class_name = String::from_utf16_lossy(&cls[..clen]);
        if class_name == "Windows.UI.Core.CoreWindow" {
            let mut txt = [0u16; 64];
            let tlen = GetWindowTextW(hwnd, &mut txt) as usize;
            let title = String::from_utf16_lossy(&txt[..tlen]).to_ascii_lowercase();
            if title == "new notification" || title.contains("notification") {
                let out = &mut *(lparam.0 as *mut HWND);
                *out = hwnd;
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found as *mut HWND as isize));
    }
    if found.0.is_null() {
        None
    } else {
        Some(found)
    }
}

fn extract_toast_texts(uia: &IUIAutomation, hwnd: HWND) -> Option<(String, String, String)> {
    unsafe {
        let elem = uia.ElementFromHandle(hwnd).ok()?;
        let cond = uia.CreateTrueCondition().ok()?;
        let arr = elem.FindAll(TreeScope_Descendants, &cond).ok()?;
        let len = arr.Length().unwrap_or(0);
        let mut lines: Vec<String> = Vec::new();
        for i in 0..len.min(20) {
            if let Ok(item) = arr.GetElement(i) {
                if item.CurrentControlType() == Ok(UIA_TextControlTypeId) {
                    if let Ok(name) = item.CurrentName() {
                        let s = name.to_string().trim().to_string();
                        if !s.is_empty() && !lines.contains(&s) {
                            lines.push(s);
                        }
                    }
                }
            }
        }
        if lines.is_empty() {
            return None;
        }
        let app = lines.first().cloned().unwrap_or_else(|| "Windows".to_string());
        let title = lines.get(1).cloned().unwrap_or_else(|| app.clone());
        let body = if lines.len() > 2 {
            lines[2..].join(" ")
        } else {
            String::new()
        };
        Some((app, title, body))
    }
}
