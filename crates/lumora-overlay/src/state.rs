use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumora_core::{RgbaColor, Settings, TrayAppSnapshot};

pub const SPECTRUM_BANDS: usize = 24;
pub const SPARKLINE_SAMPLES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandKind {
    Idle,
    Media,
    Volume,
    Brightness,
    Battery,
    Bluetooth,
    Notification,
    Clipboard,
    CapsLock,
    Timer,
    DoNotDisturb,
    ParkedShelf,
}

#[derive(Debug, Clone)]
pub struct MediaSourceEntry {
    pub aumid: String,
    pub display_name: String,
    pub is_playing: bool,
}

#[derive(Debug, Clone)]
pub struct MediaSnapshot {
    pub active: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_aumid: String,
    pub source_name: String,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub art_rgba: Option<ArtBuffer>,
    pub art_generation: u64,
    pub accent: Option<RgbaColor>,
    pub last_updated: Instant,
    pub last_playing_at: Option<Instant>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            is_playing: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_aumid: String::new(),
            source_name: String::new(),
            position_sec: 0.0,
            duration_sec: 0.0,
            art_rgba: None,
            art_generation: 0,
            accent: None,
            last_updated: Instant::now(),
            last_playing_at: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArtBuffer {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA bytes suitable for Direct2D bitmap upload.
    pub bgra: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct VolumeSnapshot {
    pub level: f32,
    pub muted: bool,
    pub until: Option<Instant>,
}

impl Default for VolumeSnapshot {
    fn default() -> Self {
        Self {
            level: 0.5,
            muted: false,
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BrightnessSnapshot {
    pub level: u8,
    pub until: Option<Instant>,
}

impl Default for BrightnessSnapshot {
    fn default() -> Self {
        Self {
            level: 80,
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatterySnapshot {
    pub percent: u8,
    pub charging: bool,
    pub saver: bool,
    pub until: Option<Instant>,
}

impl Default for BatterySnapshot {
    fn default() -> Self {
        Self {
            percent: 100,
            charging: false,
            saver: false,
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BluetoothSnapshot {
    pub device_name: String,
    pub connected: bool,
    pub battery_percent: Option<u8>,
    pub until: Option<Instant>,
}

impl Default for BluetoothSnapshot {
    fn default() -> Self {
        Self {
            device_name: String::new(),
            connected: false,
            battery_percent: None,
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NotificationSnapshot {
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub until: Option<Instant>,
}

impl Default for NotificationSnapshot {
    fn default() -> Self {
        Self {
            app_name: String::new(),
            title: String::new(),
            body: String::new(),
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClipboardSnapshot {
    pub kind_label: String,
    pub preview: String,
    pub until: Option<Instant>,
}

impl Default for ClipboardSnapshot {
    fn default() -> Self {
        Self {
            kind_label: String::new(),
            preview: String::new(),
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParkedShelfSnapshot {
    pub label: String,
    pub stack: String,
    pub until: Option<Instant>,
}

impl Default for ParkedShelfSnapshot {
    fn default() -> Self {
        Self {
            label: String::new(),
            stack: "Work".to_string(),
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CapsLockSnapshot {
    pub caps_on: bool,
    pub num_on: bool,
    pub label: String,
    pub until: Option<Instant>,
}

impl Default for CapsLockSnapshot {
    fn default() -> Self {
        Self {
            caps_on: false,
            num_on: false,
            label: String::new(),
            until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimerSnapshot {
    pub running: bool,
    pub paused: bool,
    pub total_sec: u32,
    pub remaining_sec: f32,
    pub label: String,
    pub finished_until: Option<Instant>,
}

impl Default for TimerSnapshot {
    fn default() -> Self {
        Self {
            running: false,
            paused: false,
            total_sec: 0,
            remaining_sec: 0.0,
            label: String::new(),
            finished_until: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DndSnapshot {
    pub enabled: bool,
    pub until: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct PrivacySnapshot {
    pub mic_active: bool,
    pub cam_active: bool,
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub wifi_ssid: String,
    pub wifi_signal: u8,
    pub cpu_history: Vec<f32>,
    pub ram_history: Vec<f32>,
}

impl Default for HardwareSnapshot {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            ram_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            net_down_kbps: 0.0,
            net_up_kbps: 0.0,
            wifi_ssid: String::new(),
            wifi_signal: 0,
            cpu_history: vec![0.0; SPARKLINE_SAMPLES],
            ram_history: vec![0.0; SPARKLINE_SAMPLES],
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommandBarState {
    pub active: bool,
    pub query: String,
    pub output: String,
}

impl Default for CommandBarState {
    fn default() -> Self {
        Self {
            active: false,
            query: String::new(),
            output: "Type math (= 1450*0.18), 25m focus, taskmgr, snip, or lock".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SharedState {
    pub media: MediaSnapshot,
    pub media_sources: Vec<MediaSourceEntry>,
    pub preferred_source_aumid: Option<String>,
    pub spectrum_bands: [f32; SPECTRUM_BANDS],
    pub audio_muted: bool,
    pub wifi_radio_on: bool,
    pub bluetooth_radio_on: bool,
    pub night_light_on: bool,
    pub keep_awake: bool,
    pub mic_muted: bool,
    pub is_maximized_window: bool,
    pub active_beam_qr: Option<(String, usize, Vec<bool>)>,
    pub active_lyric: String,
    pub next_lyric: String,
    pub volume: VolumeSnapshot,
    pub brightness: BrightnessSnapshot,
    pub battery: BatterySnapshot,
    pub bluetooth: BluetoothSnapshot,
    pub notification: NotificationSnapshot,
    pub clipboard: ClipboardSnapshot,
    pub parked_shelf: ParkedShelfSnapshot,
    pub caps_lock: CapsLockSnapshot,
    pub timer: TimerSnapshot,
    pub dnd: DndSnapshot,
    pub privacy: PrivacySnapshot,
    pub hardware: HardwareSnapshot,
    pub tray_apps: Vec<TrayAppSnapshot>,
    pub command_bar: CommandBarState,
    pub active_shelf_stack: String,
    pub clipboard_include_pinned: bool,
    pub show_overview_alerts: bool,
    pub clip_scroll: usize,
    pub shelf_scroll: usize,
    pub focus_scroll: usize,
    pub notif_scroll: usize,
    pub focus_mode: u8,
    pub focus_blocks_mins: u32,
    pub stopwatch_sec: f64,
    pub stopwatch_running: bool,
    pub pomodoro_done_today: u32,
    pub clip_filter: u8,
    pub shelf_view_clips: bool,
    pub finance_is_income: bool,
    pub finance_preset_idx: usize,
    pub transfer_send_mode: bool,
    pub tab_slide_offset: f32,
    pub media_command_queue: Vec<MediaCommand>,
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
    SeekRatio(f64),
    SelectSource(String),
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            media: MediaSnapshot::default(),
            media_sources: Vec::new(),
            preferred_source_aumid: None,
            spectrum_bands: [0.0; SPECTRUM_BANDS],
            audio_muted: false,
            wifi_radio_on: true,
            bluetooth_radio_on: false,
            night_light_on: false,
            keep_awake: false,
            mic_muted: false,
            is_maximized_window: false,
            active_beam_qr: None,
            active_lyric: String::new(),
            next_lyric: String::new(),
            volume: VolumeSnapshot::default(),
            brightness: BrightnessSnapshot::default(),
            battery: BatterySnapshot::default(),
            bluetooth: BluetoothSnapshot::default(),
            notification: NotificationSnapshot::default(),
            clipboard: ClipboardSnapshot::default(),
            parked_shelf: ParkedShelfSnapshot::default(),
            caps_lock: CapsLockSnapshot::default(),
            timer: TimerSnapshot::default(),
            dnd: DndSnapshot::default(),
            privacy: PrivacySnapshot::default(),
            hardware: HardwareSnapshot::default(),
            tray_apps: Vec::new(),
            command_bar: CommandBarState::default(),
            active_shelf_stack: "Work".to_string(),
            clipboard_include_pinned: false,
            show_overview_alerts: false,
            clip_scroll: 0,
            shelf_scroll: 0,
            focus_scroll: 0,
            notif_scroll: 0,
            focus_mode: 1,
            focus_blocks_mins: 25,
            stopwatch_sec: 0.0,
            stopwatch_running: false,
            pomodoro_done_today: 0,
            clip_filter: 0,
            shelf_view_clips: false,
            finance_is_income: false,
            finance_preset_idx: 0,
            transfer_send_mode: false,
            tab_slide_offset: 0.0,
            media_command_queue: Vec::new(),
        }
    }
}

pub static GLOBAL_STATE: LazyLock<Mutex<SharedState>> = LazyLock::new(|| Mutex::new(SharedState::default()));
pub static OVERLAY_DIRTY_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[inline]
pub fn bump_overlay_dirty() {
    OVERLAY_DIRTY_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn choose_active_kind(state: &SharedState, settings: &Settings, now: Instant) -> IslandKind {
    let active_until = |t: Option<Instant>| t.map(|end| end > now).unwrap_or(false);

    if active_until(state.parked_shelf.until) {
        return IslandKind::ParkedShelf;
    }
    if settings.volume && active_until(state.volume.until) {
        return IslandKind::Volume;
    }
    if settings.brightness && active_until(state.brightness.until) {
        return IslandKind::Brightness;
    }
    if settings.caps_lock && active_until(state.caps_lock.until) {
        return IslandKind::CapsLock;
    }
    if settings.bluetooth_indicator && active_until(state.bluetooth.until) {
        return IslandKind::Bluetooth;
    }
    if settings.do_not_disturb_indicator && active_until(state.dnd.until) {
        return IslandKind::DoNotDisturb;
    }
    if settings.notifications
        && !settings.privacy_shield
        && active_until(state.notification.until)
        && !(settings.notification_respect_dnd && state.dnd.enabled)
    {
        return IslandKind::Notification;
    }
    if settings.clipboard && !settings.privacy_shield && active_until(state.clipboard.until) {
        return IslandKind::Clipboard;
    }
    if settings.battery && active_until(state.battery.until) {
        return IslandKind::Battery;
    }
    if settings.timer && (state.timer.running || active_until(state.timer.finished_until)) {
        return IslandKind::Timer;
    }
    if settings.media && state.media.active {
        if state.media.is_playing {
            return IslandKind::Media;
        }
        if let Some(lp) = state.media.last_playing_at {
            if now.saturating_duration_since(lp) <= Duration::from_secs(4) {
                return IslandKind::Media;
            }
        }
    }
    IslandKind::Idle
}

pub fn start_timer(seconds: u32, label: &str) {
    let mut state = GLOBAL_STATE.lock().unwrap();
    state.timer = TimerSnapshot {
        running: true,
        paused: false,
        total_sec: seconds,
        remaining_sec: seconds as f32,
        label: label.to_string(),
        finished_until: None,
    };
}

pub fn toggle_timer_pause() {
    let mut state = GLOBAL_STATE.lock().unwrap();
    if state.timer.running {
        state.timer.paused = !state.timer.paused;
    }
}

pub fn stop_timer() {
    let mut state = GLOBAL_STATE.lock().unwrap();
    state.timer = TimerSnapshot::default();
}

pub fn tick_timer(dt: f32) {
    let mut state = GLOBAL_STATE.lock().unwrap();
    if state.timer.running && !state.timer.paused {
        state.timer.remaining_sec = (state.timer.remaining_sec - dt).max(0.0);
        if state.timer.remaining_sec <= 0.0 {
            state.timer.running = false;
            state.timer.finished_until = Some(Instant::now() + Duration::from_secs(4));
        }
    }
}

pub fn evaluate_command(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "Type math (= 1450*0.18), 25m focus, taskmgr, snip, or lock".to_string();
    }
    if let Some(expr) = s.strip_prefix('=') {
        let e = expr.trim();
        if let Some(val) = eval_simple_math(e) {
            return format!("= {:.4}", val)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string();
        }
        return "Check math expression (+ - * /)".to_string();
    }
    let lower = s.to_ascii_lowercase();
    if lower == "taskmgr" || lower == "task manager" {
        return "Press Enter to open Task Manager".to_string();
    }
    if lower == "snip" || lower == "screenshot" {
        return "Press Enter to open Screenshot Snip".to_string();
    }
    if lower == "lock" || lower == "lock pc" {
        return "Press Enter to lock Windows".to_string();
    }
    if lower == "display" {
        return "Press Enter to open Display Settings".to_string();
    }
    if lower.contains("focus") || lower == "25m" {
        return "Press Enter to start 25:00 Focus timer".to_string();
    }
    if lower.contains("clip") {
        return "Press Enter to open Clipboard".to_string();
    }
    format!("Ready: {s}")
}

fn eval_simple_math(expr: &str) -> Option<f64> {
    let clean: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit() || "+-*/.".contains(c)) {
        return None;
    }
    // Simple left-to-right precedence parser (+,- then *,/)
    let mut nums = Vec::new();
    let mut ops = Vec::new();
    let mut cur = String::new();
    for (i, ch) in clean.chars().enumerate() {
        if "+-*/".contains(ch) && !(ch == '-' && (i == 0 || cur.is_empty())) {
            nums.push(cur.parse::<f64>().ok()?);
            cur.clear();
            ops.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if cur.is_empty() {
        return None;
    }
    nums.push(cur.parse::<f64>().ok()?);

    let mut i = 0;
    while i < ops.len() {
        if ops[i] == '*' || ops[i] == '/' {
            let rhs = nums.remove(i + 1);
            let lhs = nums[i];
            nums[i] = if ops[i] == '*' {
                lhs * rhs
            } else if rhs.abs() > 1e-12 {
                lhs / rhs
            } else {
                return None;
            };
            ops.remove(i);
        } else {
            i += 1;
        }
    }

    let mut acc = nums[0];
    for (idx, op) in ops.iter().enumerate() {
        match op {
            '+' => acc += nums[idx + 1],
            '-' => acc -= nums[idx + 1],
            _ => {}
        }
    }
    Some(acc)
}
