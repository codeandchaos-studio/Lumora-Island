pub mod avatars;
pub mod brand;
pub mod calendar;
pub mod color;
pub mod credentials;
pub mod data;
pub mod ipc;
pub mod live_data;
pub mod prayer;
pub mod qr;
pub mod reminders;
pub mod settings;
pub mod storage;
pub mod themes;
pub mod updater;
pub mod wallpapers;
pub mod widgets;

pub use avatars::{AVATARS, AvatarAsset, AvatarGroup, find_avatar};
pub use brand::*;
pub use color::RgbaColor;
pub use data::{
    CalendarEventItem, ClipboardItem, FinanceEntry, FinanceStore, LumoraUserData, NoteItem,
    NotificationHistoryItem, PinnedWebSite, ProfileTrigger, QuickNote, RecentLaunchItem,
    ReminderItem, RuntimeTelemetry, SavedWindowRect, ScreenTimeStore, ShelfItem, TriggerKind,
    TrayAppSnapshot, WaterLog, WindowLayoutPreset,
};
pub use live_data::LiveWidgetsSnapshot;
pub use prayer::PrayerTimesSnapshot;
pub use settings::*;
pub use themes::{ThemePalette, THEME_PALETTES, find_theme};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_is_lumora_obsidian() {
        let s = Settings::default();
        assert_eq!(s.theme_preset, "lumora-obsidian");
        assert_eq!(s.shape_style, ShapeStyle::Notch);
    }

    #[test]
    fn bottom_anchor_converts_notch_and_line_to_pill() {
        let mut s = Settings::default();
        s.position = Position::BottomCenter;
        s.shape_style = ShapeStyle::Line;
        let clean = s.sanitized();
        assert_eq!(clean.shape_style, ShapeStyle::Pill);
    }

    #[test]
    fn hex_parsing_and_theme_switching() {
        let mut s = Settings::default();
        s.apply_theme_preset("slate");
        assert_eq!(s.theme_preset, "slate");
        let resolved = s.resolved_colors();
        assert_eq!(resolved.bg.to_hex_rgb(), "#101724");
    }

    #[test]
    fn semver_and_release_json_detection() {
        assert!(updater::is_newer_version("2.0.0", "2.1.0"));
        assert!(!updater::is_newer_version("2.0.0", "2.0.0"));
        assert!(!updater::is_newer_version("2.1.0", "2.0.9"));

        let sample = r#"{
            "tag_name": "v2.1.0",
            "assets": [
                {"name": "LumoraIsland-Setup-2.1.0.exe", "browser_download_url": "https://example.com/setup.exe"},
                {"name": "LumoraIsland-Portable-2.1.0.exe", "browser_download_url": "https://example.com/portable.exe"}
            ]
        }"#;
        let info = updater::parse_release_json("2.0.0", sample).expect("should detect newer release");
        assert_eq!(info.version, "2.1.0");
        assert_eq!(info.setup_url.as_deref(), Some("https://example.com/setup.exe"));
        assert_eq!(info.portable_url.as_deref(), Some("https://example.com/portable.exe"));
    }

    #[test]
    fn zero_data_loss_migration_and_backup_recovery() {
        let tmp = std::env::temp_dir().join("lumora_core_migration_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // Simulate legacy v1.0.0 settings.json
        let mut legacy = Settings::default();
        legacy.display_name = "CustomUser".to_string();
        legacy.custom_accent_hex = "#FF5500".to_string();
        std::fs::write(
            tmp.join(SETTINGS_FILE_NAME),
            serde_json::to_string_pretty(&legacy).unwrap(),
        )
        .unwrap();

        let migrated = storage::load_user_data_from_dir(&tmp);
        assert_eq!(migrated.settings.display_name, "CustomUser");
        assert_eq!(migrated.settings.custom_accent_hex, "#FF5500");

        // Save unified JSON + corrupt primary -> verify backup recovery
        let mut updated = migrated;
        updated.notes.push(NoteItem {
            id: 1,
            text: "Keep me safe".to_string(),
            done: false,
            created_unix: 100,
        });
        storage::save_user_data_to_dir(&tmp, &updated).unwrap();
        updated.notes.push(NoteItem {
            id: 2,
            text: "Second save creates .bak".to_string(),
            done: true,
            created_unix: 200,
        });
        storage::save_user_data_to_dir(&tmp, &updated).unwrap();

        // Corrupt primary JSON
        std::fs::write(tmp.join(DATA_FILE_NAME), "{broken json").unwrap();
        let recovered = storage::load_user_data_from_dir(&tmp);
        assert_eq!(recovered.settings.display_name, "CustomUser");
        assert_eq!(recovered.notes.len(), 1);
        assert_eq!(recovered.notes[0].text, "Keep me safe");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn embedded_26_avatars_load_cleanly() {
        assert_eq!(AVATARS.len(), 26);
        assert_eq!(find_avatar("girl_08").id, "girl_08");
        assert!(find_avatar("boy_01").png_bytes.starts_with(b"\x89PNG"));
    }

    #[test]
    fn removes_drop_and_units_and_upgrades_red_mic_dot() {
        let mut s = Settings::default();
        s.module_order = vec![
            "overview".to_string(),
            "drop".to_string(),
            "weather".to_string(),
            "clipboard".to_string(),
        ];
        s.mic_dot_hex = "#FF9500".to_string();
        let clean = s.sanitized();
        assert!(!clean.module_order.iter().any(|m| m == "drop" || m == "weather"));
        assert_eq!(clean.module_order, vec!["overview", "clipboard", "shelf", "focus", "system"]);
        assert_eq!(clean.mic_dot_hex, "#EF4444");
    }

    #[test]
    fn parses_natural_reminders_and_ics_calendar() {
        let now = 1_700_000_000u64;
        let r = reminders::parse_natural_reminder("call mom in 30m", now, 0);
        assert_eq!(r.text, "call mom");
        assert_eq!(r.due_unix, now + 1800);

        let r2 = reminders::parse_natural_reminder("standup tomorrow at 9:30am", now, 0);
        assert_eq!(r2.text, "standup");
        assert!(r2.due_unix > now);

        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:evt-1\r\nSUMMARY:Design Sync\r\nLOCATION:Meet\r\nDTSTART:20231114T230000Z\r\nDTEND:20231114T234500Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let events = calendar::parse_ics_events(ics, now, 0);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Design Sync");
        assert_eq!(events[0].location, "Meet");
    }

    #[test]
    fn qr_encoder_and_prayer_sun_arc_work() {
        let mat = qr::encode_qr("https://lumora.app/share");
        assert!(mat.size >= 21);
        assert!(mat.get(0, 0));
        assert!(mat.to_svg(true).contains("<svg"));

        let pr = prayer::compute_prayer_times("London", 51.5074, -0.1278, 0.0, 1_700_050_000, 0);
        assert_eq!(pr.city, "London");
        assert!(pr.fajr.contains(':'));
        assert!(pr.dhuhr.contains(':'));
        assert!(!pr.next_countdown.is_empty());
    }

    #[test]
    fn bundled_wallpapers_and_unified_widgets_exist() {
        assert_eq!(wallpapers::WALLPAPERS.len(), 10);
        for w in wallpapers::WALLPAPERS {
            assert!(w.bytes.len() > 10_000);
        }
        assert!(widgets::WIDGET_CATALOG.len() >= 110);
        assert_eq!(widgets::WidgetCategory::ALL.len(), 12);
        assert_eq!(widgets::DESKTOP_PROFILES.len(), 6);
        assert!(widgets::find_widget("pomodoro").is_some());
        assert!(widgets::find_widget("companion-faces").is_some());
        assert!(widgets::find_widget("microphone").is_some());
    }

    #[test]
    fn defaults_and_sanitization_have_zero_dummy_data() {
        let d = LumoraUserData::default();
        assert!(d.finance.entries.is_empty());
        assert_eq!(d.finance.monthly_budget, 0.0);
        assert_eq!(d.water_log.ml, 0);
        assert!(d.pinned_sites.is_empty());
        assert!(d.settings.weather_city.is_empty());
        assert!(d.settings.prayer_city.is_empty());

        // Legacy seed data is purged cleanly on sanitize
        let mut legacy = LumoraUserData::default();
        legacy.water_log.ml = 1200;
        legacy.finance.monthly_budget = 2500.0;
        legacy.finance.entries.push(FinanceEntry {
            id: 1,
            is_income: true,
            amount: 3200.0,
            category: "Salary".to_string(),
            account: "Main space".to_string(),
            note: "Monthly deposit".to_string(),
            date_label: "Dec 15".to_string(),
            timestamp_unix: 0,
        });
        legacy.finance.entries.push(FinanceEntry {
            id: 2,
            is_income: false,
            amount: 14.50,
            category: "Coffee".to_string(),
            account: "Main space".to_string(),
            note: "Espresso & pastry".to_string(),
            date_label: "Today".to_string(),
            timestamp_unix: 0,
        });
        legacy.settings.prayer_enabled = false;
        legacy.settings.prayer_city = "London".to_string();
        legacy.settings.prayer_lat = 51.5074;
        let clean = legacy.sanitized();
        assert!(clean.finance.entries.is_empty());
        assert_eq!(clean.finance.monthly_budget, 0.0);
        assert_eq!(clean.water_log.ml, 0);
        assert!(clean.settings.prayer_city.is_empty());
    }

    #[test]
    fn unpackaged_test_runner_reports_non_store_runtime() {
        // Cargo test binaries run unpackaged unless LUMORA_STORE_BUILD=1 is set at compile time.
        assert_eq!(storage::is_store_packaged(), option_env!("LUMORA_STORE_BUILD") == Some("1"));
    }
}
