use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lumora_core::{
    OVERLAY_MUTEX_NAME, Position, SETTINGS_EVENT_NAME, Settings, ShapeStyle,
    TOGGLE_VISIBILITY_EVENT_NAME, ipc, storage,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, HWND_NOTOPMOST, HWND_TOPMOST,
    MSG, PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    WM_APP, WM_CLIPBOARDUPDATE, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

use crate::backdrop::DwmBackdrop;
use crate::monitor;
use crate::physics::{SpringValue, spring_params};
use crate::renderer::{HitAction, HitTarget, IslandRenderer, RENDER_PAD_X, RENDER_PAD_Y};
use crate::state::{
    GLOBAL_STATE, IslandKind, MediaCommand, choose_active_kind, start_timer, stop_timer,
    tick_timer,
};
use crate::tray::{
    CMD_EXIT, CMD_OPEN_CONTROL, CMD_SHAPE_NOTCH, CMD_SHAPE_PILL, CMD_SHAPE_WIN11, CMD_THEME_BASE,
    CMD_TIMER_5M, CMD_TIMER_25M, CMD_TIMER_STOP, CMD_TOGGLE_ENABLED, TrayIcon, WM_TRAY_CALLBACK,
    launch_control_center,
};
use crate::watchers;

const HOTKEY_HIDE_SHOW_ID: i32 = 1;
const RENDER_TIMER_ID: usize = 10;
const WM_APP_RELOAD_SETTINGS: u32 = WM_APP + 0x201;
const WM_APP_TOGGLE_HIDE: u32 = WM_APP + 0x202;

static USER_HIDDEN: AtomicBool = AtomicBool::new(false);
static HOVERED: AtomicBool = AtomicBool::new(false);
static CLICK_EXPANDED: AtomicBool = AtomicBool::new(false);
static ACTIVE_TAB: AtomicUsize = AtomicUsize::new(0);
static LAST_SCALE: Mutex<f32> = Mutex::new(1.0);
static LAST_PILL_ORIGIN: Mutex<(i32, i32, f32, f32)> = Mutex::new((0, 0, 200.0, 36.0));
static HIT_TARGETS_CACHE: Mutex<(Vec<HitTarget>, Option<D2D_RECT_F>)> =
    Mutex::new((Vec::new(), None));
static HOVERED_BTN: Mutex<Option<usize>> = Mutex::new(None);
static LIVE_SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);

fn current_settings() -> Settings {
    let mut guard = LIVE_SETTINGS.lock().unwrap();
    if let Some(ref s) = *guard {
        s.clone()
    } else {
        let loaded = storage::load_settings();
        *guard = Some(loaded.clone());
        loaded
    }
}

fn reload_settings_now(hwnd: HWND) {
    let s = storage::load_settings();
    *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
    apply_hotkey(hwnd, &s);
}

fn parse_modifiers(name: &str) -> HOT_KEY_MODIFIERS {
    let base = match name {
        "ctrl_shift" => MOD_CONTROL | MOD_SHIFT,
        "alt_shift" => MOD_ALT | MOD_SHIFT,
        "win_alt" => MOD_WIN | MOD_ALT,
        "ctrl_alt_shift" => MOD_CONTROL | MOD_ALT | MOD_SHIFT,
        _ => MOD_CONTROL | MOD_ALT,
    };
    base | MOD_NOREPEAT
}

fn apply_hotkey(hwnd: HWND, settings: &Settings) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, HOTKEY_HIDE_SHOW_ID);
        if settings.hide_show_hotkey_enabled {
            let vk = settings
                .hide_show_key
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase() as u32)
                .unwrap_or('D' as u32);
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_HIDE_SHOW_ID,
                parse_modifiers(&settings.hide_show_modifiers),
                vk,
            );
        }
    }
}

fn to_content_pt(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = *LAST_SCALE.lock().unwrap();
    (x / scale.max(0.1), y / scale.max(0.1))
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_HIDE_SHOW_ID {
                let next = !USER_HIDDEN.load(Ordering::Relaxed);
                USER_HIDDEN.store(next, Ordering::Relaxed);
            }
            LRESULT(0)
        }
        WM_APP_RELOAD_SETTINGS => {
            reload_settings_now(hwnd);
            LRESULT(0)
        }
        WM_APP_TOGGLE_HIDE => {
            let next = !USER_HIDDEN.load(Ordering::Relaxed);
            USER_HIDDEN.store(next, Ordering::Relaxed);
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            watchers::system::on_clipboard_changed();
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !HOVERED.swap(true, Ordering::Relaxed) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }
            let (cx, cy) = to_content_pt(lparam);
            let cache = HIT_TARGETS_CACHE.lock().unwrap();
            let mut found_btn = None;
            for (i, t) in cache.0.iter().enumerate() {
                if cx >= t.rect.left && cx <= t.rect.right && cy >= t.rect.top && cy <= t.rect.bottom {
                    if matches!(
                        t.action,
                        HitAction::MediaPrev | HitAction::MediaTogglePlay | HitAction::MediaNext
                    ) {
                        found_btn = Some(i);
                    }
                    break;
                }
            }
            *HOVERED_BTN.lock().unwrap() = found_btn;
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            HOVERED.store(false, Ordering::Relaxed);
            *HOVERED_BTN.lock().unwrap() = None;
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let cur = ACTIVE_TAB.load(Ordering::Relaxed);
            if delta < 0 {
                ACTIVE_TAB.store((cur + 1) % 4, Ordering::Relaxed);
            } else if delta > 0 {
                ACTIVE_TAB.store((cur + 3) % 4, Ordering::Relaxed);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (cx, cy) = to_content_pt(lparam);
            let cache = HIT_TARGETS_CACHE.lock().unwrap().clone();
            let mut handled = false;
            for t in &cache.0 {
                if cx >= t.rect.left && cx <= t.rect.right && cy >= t.rect.top && cy <= t.rect.bottom {
                    handled = true;
                    match t.action {
                        HitAction::MediaTogglePlay => {
                            GLOBAL_STATE.lock().unwrap().media_command_queue.push(MediaCommand::TogglePlayPause);
                        }
                        HitAction::MediaNext => {
                            GLOBAL_STATE.lock().unwrap().media_command_queue.push(MediaCommand::Next);
                        }
                        HitAction::MediaPrev => {
                            GLOBAL_STATE.lock().unwrap().media_command_queue.push(MediaCommand::Previous);
                        }
                        HitAction::MediaScrub => {
                            if let Some(rc) = cache.1 {
                                let w = (rc.right - rc.left).max(1.0);
                                let ratio = ((cx - rc.left) / w).clamp(0.0, 1.0) as f64;
                                GLOBAL_STATE.lock().unwrap().media_command_queue.push(MediaCommand::SeekRatio(ratio));
                            }
                        }
                        HitAction::SelectSource(idx) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            if let Some(src) = st.media_sources.get(idx).cloned() {
                                st.preferred_source_aumid = Some(src.aumid.clone());
                                st.media_command_queue.push(MediaCommand::SelectSource(src.aumid));
                            }
                        }
                        HitAction::SelectTab(tab) => {
                            ACTIVE_TAB.store(tab, Ordering::Relaxed);
                        }
                        HitAction::TimerPreset(secs) => {
                            start_timer(secs, &format!("{}m Focus", secs / 60));
                        }
                        HitAction::TimerTogglePause => crate::state::toggle_timer_pause(),
                        HitAction::TimerStop => stop_timer(),
                        HitAction::OpenControl => launch_control_center(),
                    }
                    break;
                }
            }
            if !handled {
                let next = !CLICK_EXPANDED.load(Ordering::Relaxed);
                CLICK_EXPANDED.store(next, Ordering::Relaxed);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            post_message_trigger_menu();
            LRESULT(0)
        }
        WM_TRAY_CALLBACK => {
            let evt = (lparam.0 & 0xFFFF) as u32;
            if evt == WM_LBUTTONUP {
                launch_control_center();
            } else if evt == WM_RBUTTONUP {
                post_message_trigger_menu();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as usize;
            handle_menu_command(hwnd, cmd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = UnregisterHotKey(hwnd, HOTKEY_HIDE_SHOW_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

static MENU_REQUESTED: AtomicBool = AtomicBool::new(false);

fn post_message_trigger_menu() {
    MENU_REQUESTED.store(true, Ordering::Relaxed);
}

fn handle_menu_command(hwnd: HWND, cmd: usize) {
    let mut settings = current_settings();
    let mut changed = false;
    match cmd {
        CMD_OPEN_CONTROL => launch_control_center(),
        CMD_TOGGLE_ENABLED => {
            settings.enabled = !settings.enabled;
            changed = true;
        }
        CMD_SHAPE_NOTCH => {
            settings.shape_style = ShapeStyle::Notch;
            changed = true;
        }
        CMD_SHAPE_PILL => {
            settings.shape_style = ShapeStyle::Pill;
            changed = true;
        }
        CMD_SHAPE_WIN11 => {
            settings.shape_style = ShapeStyle::Win11;
            changed = true;
        }
        CMD_TIMER_5M => start_timer(300, "5m Focus"),
        CMD_TIMER_25M => start_timer(1500, "25m Pomodoro"),
        CMD_TIMER_STOP => stop_timer(),
        CMD_EXIT => unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
        },
        _ if cmd >= CMD_THEME_BASE && cmd < CMD_THEME_BASE + lumora_core::THEME_PALETTES.len() => {
            let idx = cmd - CMD_THEME_BASE;
            let id = lumora_core::THEME_PALETTES[idx].id;
            settings.apply_theme_preset(id);
            changed = true;
        }
        _ => {}
    }

    if changed {
        *LIVE_SETTINGS.lock().unwrap() = Some(settings.clone());
        let _ = storage::save_settings(&settings);
    }
}

fn target_dimensions(kind: IslandKind, expanded: bool, _settings: &Settings) -> (f32, f32) {
    match kind {
        IslandKind::Idle => {
            if expanded {
                (380.0, 176.0)
            } else {
                (212.0, 34.0)
            }
        }
        IslandKind::Media => {
            if expanded {
                (390.0, 184.0)
            } else {
                (260.0, 36.0)
            }
        }
        IslandKind::Volume | IslandKind::Brightness | IslandKind::Battery => (270.0, 38.0),
        IslandKind::Notification | IslandKind::Clipboard => (320.0, 42.0),
        IslandKind::Bluetooth => (295.0, 38.0),
        IslandKind::CapsLock | IslandKind::DoNotDisturb => (205.0, 34.0),
        IslandKind::Timer => (240.0, 36.0),
    }
}

pub fn run_overlay_blocking() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Single-instance guard
        let mutex_wide: Vec<u16> = OsStr::new(OVERLAY_MUTEX_NAME)
            .encode_wide()
            .chain(Some(0))
            .collect();
        let mutex = CreateMutexW(None, true, PCWSTR(mutex_wide.as_ptr())).ok();
        if GetLastError().0 == 183 {
            // Already running: wake Control Center or return cleanly
            ipc::signal_settings_changed();
            return;
        }
        let _keep_mutex = mutex;

        let class_wide: Vec<u16> = OsStr::new("LumoraIslandOverlayWindow")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(overlay_wnd_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(class_wide.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let title_wide: Vec<u16> = OsStr::new("Lumora Island").encode_wide().chain(Some(0)).collect();
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            PCWSTR(class_wide.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            WS_POPUP,
            0,
            0,
            240,
            60,
            None,
            None,
            hinst,
            None,
        )
        .expect("Failed creating Lumora Island overlay window");

        let settings = current_settings();
        apply_hotkey(hwnd, &settings);

        let tray = TrayIcon::new(hwnd);
        let mut renderer = IslandRenderer::new().expect("Failed initializing Direct2D renderer");
        let mut backdrop = DwmBackdrop::create();

        // Register clipboard listener on overlay window & launch native watcher threads
        watchers::start_all_watchers(hwnd);

        // Spawn lightweight event listener thread for cross-process settings reload & visibility toggle
        spawn_ipc_listener(hwnd);

        let _ = SetTimer(hwnd, RENDER_TIMER_ID, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut spring_w = SpringValue::new(212.0);
        let mut spring_h = SpringValue::new(34.0);
        let mut spring_opacity = SpringValue::new(1.0);
        let start_time = Instant::now();
        let mut last_tick = start_time;
        let mut last_topmost = true;
        let mut msg = MSG::default();

        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    watchers::stop_all_watchers();
                    drop(tray);
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if MENU_REQUESTED.swap(false, Ordering::Relaxed) {
                tray.show_context_menu();
            }

            let now = Instant::now();
            let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.05);
            last_tick = now;
            tick_timer(dt);

            let settings = current_settings();
            let mon = monitor::resolve_target_monitor(settings.target_monitor);
            let scale = settings.size_scale * if settings.auto_dpi_scale { mon.dpi_scale } else { 1.0 };
            *LAST_SCALE.lock().unwrap() = scale;

            let fullscreen_hide = settings.auto_hide_fullscreen
                && monitor::is_fullscreen_active_on_monitor(hwnd, mon.hmonitor);
            let hidden = !settings.enabled || USER_HIDDEN.load(Ordering::Relaxed) || fullscreen_hide;

            // Unhide on hover near top edge if enabled
            let mut cursor_unhide = false;
            if hidden && settings.enabled && !fullscreen_hide && settings.unhide_on_hover {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let (ox, oy, ow, oh) = *LAST_PILL_ORIGIN.lock().unwrap();
                    if pt.x >= ox && pt.x <= ox + ow as i32 && pt.y >= oy && pt.y <= oy + (oh as i32).max(24) {
                        cursor_unhide = true;
                    }
                }
            }

            let state_snapshot = GLOBAL_STATE.lock().unwrap().clone();
            let kind = choose_active_kind(&state_snapshot, &settings, now);
            let expanded = CLICK_EXPANDED.load(Ordering::Relaxed)
                || (settings.expand_on_hover && HOVERED.load(Ordering::Relaxed))
                || (settings.media_auto_expand && kind == IslandKind::Media && state_snapshot.media.is_playing);

            let (tw, th) = target_dimensions(kind, expanded, &settings);
            spring_w.target = tw;
            spring_h.target = th;
            spring_opacity.target = if hidden && !cursor_unhide { 0.0 } else { 1.0 };

            let (stiffness, damping) = spring_params(settings.animation_style, settings.animation_speed);
            spring_w.step(dt, stiffness, damping);
            spring_h.step(dt, stiffness, damping);
            spring_opacity.step(dt, stiffness * 1.1, damping * 1.1);

            let pw = spring_w.value.max(80.0);
            let ph = spring_h.value.max(24.0);
            let op = spring_opacity.value.clamp(0.0, 1.0);

            if op <= 0.02 {
                let _ = ShowWindow(hwnd, SW_HIDE);
                backdrop.sync(
                    hwnd,
                    settings.backdrop_material,
                    settings.resolved_colors().bg,
                    settings.backdrop_tint,
                    0,
                    0,
                    0,
                    0,
                    0,
                    false,
                    settings.always_on_top,
                    false,
                );
                std::thread::sleep(Duration::from_millis(32));
                continue;
            }

            let is_notch = settings.shape_style == ShapeStyle::Notch && !settings.position.is_bottom();
            let eff_offset_y = if expanded && settings.separate_expanded_offset_y {
                settings.offset_y_expanded
            } else {
                settings.offset_y
            };
            let base_margin_y = if is_notch {
                0
            } else {
                (10.0 * scale).round() as i32
            };
            let margin_x = (14.0 * scale).round() as i32;

            let mon_w = mon.rect.right - mon.rect.left;
            let scaled_pw = (pw * scale).round() as i32;
            let scaled_ph = (ph * scale).round() as i32;

            let pill_x = match settings.position {
                Position::TopLeft | Position::BottomLeft => mon.rect.left + margin_x + settings.offset_x,
                Position::TopRight | Position::BottomRight => {
                    mon.rect.right - margin_x - scaled_pw + settings.offset_x
                }
                Position::TopCenter | Position::BottomCenter => {
                    mon.rect.left + (mon_w - scaled_pw) / 2 + settings.offset_x
                }
            };
            let pill_y = if settings.position.is_bottom() {
                mon.work_rect.bottom - scaled_ph - base_margin_y - eff_offset_y
            } else {
                mon.rect.top + base_margin_y + eff_offset_y
            };

            *LAST_PILL_ORIGIN.lock().unwrap() = (pill_x, pill_y, scaled_pw as f32, scaled_ph as f32);

            let win_x = pill_x - (RENDER_PAD_X * scale).round() as i32;
            let win_y = pill_y - if is_notch { 0 } else { (RENDER_PAD_Y * scale).round() as i32 };

            if settings.always_on_top != last_topmost {
                last_topmost = settings.always_on_top;
                let _ = SetWindowPos(
                    hwnd,
                    if settings.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }

            let corner_r = ((ph * 0.45).min(24.0) * scale).round() as i32;
            backdrop.sync(
                hwnd,
                settings.backdrop_material,
                settings.resolved_colors().bg,
                settings.backdrop_tint,
                pill_x,
                pill_y,
                scaled_pw,
                scaled_ph,
                corner_r,
                is_notch,
                settings.always_on_top,
                op > 0.25,
            );

            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            let hovered_btn = *HOVERED_BTN.lock().unwrap();
            renderer.render_frame(
                hwnd,
                win_x,
                win_y,
                pw,
                ph,
                scale,
                op,
                kind,
                expanded,
                ACTIVE_TAB.load(Ordering::Relaxed),
                hovered_btn,
                &settings,
                &state_snapshot,
                now,
                (now - start_time).as_secs_f64(),
            );

            {
                let mut cache = HIT_TARGETS_CACHE.lock().unwrap();
                cache.0.clone_from(&renderer.hit_targets);
                cache.1 = renderer.last_scrubber_rect;
            }

            let frame_ms = if settings.target_fps > 0 {
                (1000 / settings.target_fps.clamp(24, 240)) as u64
            } else if !spring_w.is_settled()
                || !spring_h.is_settled()
                || !spring_opacity.is_settled()
                || (kind == IslandKind::Media && state_snapshot.media.is_playing)
            {
                14
            } else {
                33
            };
            std::thread::sleep(Duration::from_millis(frame_ms));
        }
    }
}

fn spawn_ipc_listener(hwnd: HWND) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || unsafe {
        let reload_wide: Vec<u16> = OsStr::new(SETTINGS_EVENT_NAME)
            .encode_wide()
            .chain(Some(0))
            .collect();
        let toggle_wide: Vec<u16> = OsStr::new(TOGGLE_VISIBILITY_EVENT_NAME)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let reload_ev = CreateEventW(None, false, false, PCWSTR(reload_wide.as_ptr())).ok();
        let toggle_ev = CreateEventW(None, false, false, PCWSTR(toggle_wide.as_ptr())).ok();

        loop {
            if let Some(ev) = reload_ev {
                if WaitForSingleObject(ev, 80) == windows::Win32::Foundation::WAIT_OBJECT_0 {
                    let target = HWND(hwnd_raw as *mut std::ffi::c_void);
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        WM_APP_RELOAD_SETTINGS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            if let Some(ev) = toggle_ev {
                if WaitForSingleObject(ev, 20) == windows::Win32::Foundation::WAIT_OBJECT_0 {
                    let target = HWND(hwnd_raw as *mut std::ffi::c_void);
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        WM_APP_TOGGLE_HIDE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    });
}
