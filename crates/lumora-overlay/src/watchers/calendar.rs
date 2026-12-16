use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lumora_core::{calendar, reminders, storage, updater};

use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(calendar_and_reminder_loop);
}

fn calendar_and_reminder_loop() {
    let mut last_ics_fetch = 0u64;
    let mut last_ics_url = String::new();

    while !should_stop() {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let tz = reminders::local_tz_offset_secs();

        let mut data = storage::load_user_data();
        let mut changed = false;

        // 1. Trigger due Reminders cleanly as built-in Notch Notifications
        for rem in data.reminders.iter_mut() {
            if !rem.completed && !rem.triggered && rem.due_unix <= now_unix {
                rem.triggered = true;
                changed = true;
                let item = lumora_core::NotificationHistoryItem {
                    id: now_unix.wrapping_mul(37) ^ rem.id,
                    app_name: "Reminder".to_string(),
                    title: "Lumora Reminder".to_string(),
                    body: rem.text.clone(),
                    time_label: "Now".to_string(),
                    timestamp_unix: now_unix,
                };
                data.notifications.insert(0, item);
            }
            let updated_label = reminders::format_due_label(rem.due_unix, now_unix, tz);
            if rem.due_label != updated_label {
                rem.due_label = updated_label;
                changed = true;
            }
        }

        // 2. Sync private .ics Calendar feed (every 10 minutes or on URL change)
        let url = data.settings.calendar_ics_url.trim().to_string();
        if data.settings.calendar_enabled
            && url.starts_with("http")
            && (url != last_ics_url || now_unix.saturating_sub(last_ics_fetch) >= 600)
        {
            last_ics_url = url.clone();
            last_ics_fetch = now_unix;
            if let Ok(raw_ics) = updater::fetch_https_text(&url) {
                let parsed = calendar::parse_ics_events(&raw_ics, now_unix, tz);
                data.calendar_events = parsed;
                changed = true;
            }
        }

        if changed {
            let _ = storage::save_user_data(&data);
        }

        for _ in 0..10 {
            if should_stop() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}
