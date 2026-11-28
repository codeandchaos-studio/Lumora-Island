use std::collections::HashSet;
use std::time::{Duration, Instant};

use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use crate::state::GLOBAL_STATE;
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(notifications_loop);
}

fn notifications_loop() {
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

                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.notification.app_name = app_name;
                            st.notification.title = title;
                            st.notification.body = body;
                            st.notification.until =
                                Some(Instant::now() + Duration::from_millis(3200));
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
