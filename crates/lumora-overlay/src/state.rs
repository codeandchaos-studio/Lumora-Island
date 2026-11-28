use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use lumora_core::{RgbaColor, Settings};

pub const SPECTRUM_BANDS: usize = 24;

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

#[derive(Debug, Clone, Default)]
pub struct HardwareSnapshot {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
}

#[derive(Debug, Clone)]
pub struct SharedState {
    pub media: MediaSnapshot,
    pub media_sources: Vec<MediaSourceEntry>,
    pub preferred_source_aumid: Option<String>,
    pub spectrum_bands: [f32; SPECTRUM_BANDS],
    pub audio_muted: bool,
    pub volume: VolumeSnapshot,
    pub brightness: BrightnessSnapshot,
    pub battery: BatterySnapshot,
    pub bluetooth: BluetoothSnapshot,
    pub notification: NotificationSnapshot,
    pub clipboard: ClipboardSnapshot,
    pub caps_lock: CapsLockSnapshot,
    pub timer: TimerSnapshot,
    pub dnd: DndSnapshot,
    pub privacy: PrivacySnapshot,
    pub hardware: HardwareSnapshot,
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
            volume: VolumeSnapshot::default(),
            brightness: BrightnessSnapshot::default(),
            battery: BatterySnapshot::default(),
            bluetooth: BluetoothSnapshot::default(),
            notification: NotificationSnapshot::default(),
            clipboard: ClipboardSnapshot::default(),
            caps_lock: CapsLockSnapshot::default(),
            timer: TimerSnapshot::default(),
            dnd: DndSnapshot::default(),
            privacy: PrivacySnapshot::default(),
            hardware: HardwareSnapshot::default(),
            media_command_queue: Vec::new(),
        }
    }
}

pub static GLOBAL_STATE: LazyLock<Mutex<SharedState>> = LazyLock::new(|| Mutex::new(SharedState::default()));

pub fn choose_active_kind(state: &SharedState, settings: &Settings, now: Instant) -> IslandKind {
    let active_until = |t: Option<Instant>| t.map(|end| end > now).unwrap_or(false);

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
        && active_until(state.notification.until)
        && !(settings.notification_respect_dnd && state.dnd.enabled)
    {
        return IslandKind::Notification;
    }
    if settings.clipboard && active_until(state.clipboard.until) {
        return IslandKind::Clipboard;
    }
    if settings.battery && active_until(state.battery.until) {
        return IslandKind::Battery;
    }
    if settings.timer && (state.timer.running || active_until(state.timer.finished_until)) {
        return IslandKind::Timer;
    }
    if settings.media && state.media.active {
        return IslandKind::Media;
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
