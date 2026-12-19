use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lumora_core::{
    DATA_CHANGED_EVENT_NAME, LumoraUserData, OVERLAY_MUTEX_NAME, Position, SETTINGS_EVENT_NAME,
    Settings, ShapeStyle, TOGGLE_VISIBILITY_EVENT_NAME, ipc, storage,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, CloseHandle, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent, UnregisterHotKey, VK_BACK, VK_DOWN, VK_ESCAPE,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetCursorPos,
    GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IsIconic,
    IsWindowVisible, LoadCursorW, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW,
    SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowDisplayAffinity, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_DISPLAY_AFFINITY, WM_APP, WM_CHAR, WM_CLIPBOARDUPDATE, WM_COMMAND,
    WM_DESTROY, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONUP,
    WM_SETCURSOR, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const WM_MOUSEHWHEEL_MSG: u32 = 0x020E;

use crate::backdrop::DwmBackdrop;
use crate::desktop_tools::{self, TileCommand};
use crate::monitor;
use crate::physics::{SpringValue, spring_params};
use crate::renderer::{HitAction, HitTarget, IslandRenderer, RENDER_PAD_X, RENDER_PAD_Y};
use crate::renderer_v2;
use crate::shelf_drop::{self, DRAG_WOKEN};
use crate::state::{
    GLOBAL_STATE, IslandKind, MediaCommand, choose_active_kind, evaluate_command, start_timer,
    stop_timer, tick_timer,
};
use crate::tray::{
    CMD_EXIT, CMD_OPEN_CONTROL, CMD_SHAPE_LINE, CMD_SHAPE_NOTCH, CMD_SHAPE_PILL, CMD_SHAPE_WIN11,
    CMD_THEME_BASE, CMD_TIMER_5M, CMD_TIMER_25M, CMD_TIMER_STOP, CMD_TOGGLE_ENABLED, TrayIcon,
    WM_TRAY_CALLBACK, launch_control_center,
};
use crate::updater_ui;
use crate::watchers;

const HOTKEY_HIDE_SHOW_ID: i32 = 1;
const HOTKEY_COMMAND_BAR_ID: i32 = 2;
const HOTKEY_OCR_ID: i32 = 10;
const HOTKEY_COLOR_ID: i32 = 11;
const HOTKEY_CALC_ID: i32 = 12;
const HOTKEY_QR_ID: i32 = 13;
const HOTKEY_VOICE_ID: i32 = 14;
const HOTKEY_SPOTLIGHT_ALT_ID: i32 = 15;
const HOTKEY_TILE_LEFT_ID: i32 = 16;
const HOTKEY_TILE_RIGHT_ID: i32 = 17;
const HOTKEY_TILE_FILL_ID: i32 = 18;
const HOTKEY_TILE_RESTORE_ID: i32 = 19;
const HOTKEY_MISSION_UP_ID: i32 = 20;
const HOTKEY_APP_WINS_DOWN_ID: i32 = 21;
const HOTKEY_ARRANGE_R_ID: i32 = 22;
const HOTKEY_SHOT_FULL_ID: i32 = 23;
const HOTKEY_SHOT_AREA_ID: i32 = 24;
const HOTKEY_SHOT_BAR_ID: i32 = 25;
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
static HOVERED_ANY: AtomicBool = AtomicBool::new(false);
static PENDING_DRAG: Mutex<Option<(f32, f32, HitAction)>> = Mutex::new(None);
static LAST_NOTIF_ID: AtomicU64 = AtomicU64::new(0);
static LIVE_SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);
static LIVE_USER_DATA: Mutex<Option<LumoraUserData>> = Mutex::new(None);

fn current_user_data() -> LumoraUserData {
    let mut guard = LIVE_USER_DATA.lock().unwrap();
    if let Some(ref d) = *guard {
        d.clone()
    } else {
        let loaded = storage::load_user_data();
        LAST_NOTIF_ID.store(loaded.notifications.first().map(|n| n.id).unwrap_or(0), Ordering::Relaxed);
        *guard = Some(loaded.clone());
        loaded
    }
}

fn current_settings() -> Settings {
    let mut guard = LIVE_SETTINGS.lock().unwrap();
    if let Some(ref s) = *guard {
        s.clone()
    } else {
        let loaded = current_user_data().settings;
        *guard = Some(loaded.clone());
        loaded
    }
}

fn reload_settings_now(hwnd: HWND) {
    let mut data = storage::load_user_data();
    let s = data.settings.clone();
    if let Some(cmd_val) = data.extra.remove("focus_cmd") {
        if let Some(op) = cmd_val.get("op").and_then(|v| v.as_str()) {
            match op {
                "start_work" => {
                    let secs = s.pomodoro_work_mins.clamp(1, 180) * 60;
                    start_timer(secs, &format!("{}m Focus", s.pomodoro_work_mins.clamp(1, 180)));
                }
                "start_break" => {
                    let secs = s.pomodoro_break_mins.clamp(1, 60) * 60;
                    start_timer(secs, &format!("{}m Break", s.pomodoro_break_mins.clamp(1, 60)));
                }
                "pause" => crate::state::toggle_timer_pause(),
                "stop" => stop_timer(),
                _ => {}
            }
        }
        let _ = storage::save_user_data(&data);
    }
    if let Some(top) = data.notifications.first() {
        let prev = LAST_NOTIF_ID.swap(top.id, Ordering::Relaxed);
        if top.id != prev && prev != 0 && s.notifications {
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.notification.app_name = top.app_name.clone();
            st.notification.title = top.title.clone();
            st.notification.body = top.body.clone();
            st.notification.until = Some(Instant::now() + Duration::from_millis(4200));
        }
    }
    *LIVE_USER_DATA.lock().unwrap() = Some(data);
    *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
    apply_hotkey(hwnd, &s);
}

fn collapse_overlay_now() {
    HOVERED.store(false, Ordering::Relaxed);
    CLICK_EXPANDED.store(false, Ordering::Relaxed);
    DRAG_WOKEN.store(false, Ordering::Relaxed);
    *HOVERED_BTN.lock().unwrap() = None;
    HOVERED_ANY.store(false, Ordering::Relaxed);
    let mut st = GLOBAL_STATE.lock().unwrap();
    st.show_overview_alerts = false;
    st.command_bar.active = false;
}

fn run_quick_tool(cmd: u8) {
    match cmd {
        0 => {
            let _ = std::process::Command::new("taskmgr.exe").spawn();
        }
        1 => {
            let _ = std::process::Command::new("explorer.exe")
                .arg("ms-screenclip:")
                .creation_flags(0x0800_0000)
                .spawn();
        }
        2 => {
            let _ = std::process::Command::new("rundll32.exe")
                .args(["user32.dll,LockWorkStation"])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        3 => {
            let _ = std::process::Command::new("explorer.exe")
                .arg("ms-settings:display")
                .creation_flags(0x0800_0000)
                .spawn();
        }
        4 => {
            let _ = std::process::Command::new("explorer.exe")
                .arg("ms-settings:network-wifi")
                .creation_flags(0x0800_0000)
                .spawn();
        }
        _ => {}
    }
}

fn activate_tray_app(exe_path: &str) {
    let target_lower = exe_path.to_ascii_lowercase();
    struct SearchCtx {
        target: String,
        found: HWND,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ctx = &mut *(lparam.0 as *mut SearchCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                proc_h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(proc_h);
            if ok && len > 0 {
                let p = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
                if p == ctx.target {
                    ctx.found = hwnd;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        target: target_lower,
        found: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut SearchCtx as isize));
        if !ctx.found.0.is_null() {
            if IsIconic(ctx.found).as_bool() {
                let _ = ShowWindow(ctx.found, SW_RESTORE);
            }
            let _ = SetForegroundWindow(ctx.found);
            return;
        }
    }
    if !exe_path.trim().is_empty() {
        let _ = std::process::Command::new(exe_path).spawn();
    }
}

fn copy_text_to_clipboard(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = OsStr::new(text).encode_wide().chain(Some(0)).collect();
        let bytes_len = wide.len() * std::mem::size_of::<u16>();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes_len) {
            let ptr = GlobalLock(hmem);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr as *mut u8, bytes_len);
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(13, windows::Win32::Foundation::HANDLE(hmem.0));
            }
        }
        let _ = CloseClipboard();
    }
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
        let _ = UnregisterHotKey(hwnd, HOTKEY_COMMAND_BAR_ID);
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
        if settings.command_bar_hotkey_enabled {
            let vk = if settings.command_bar_key.eq_ignore_ascii_case("SPACE") {
                VK_SPACE.0 as u32
            } else {
                settings
                    .command_bar_key
                    .chars()
                    .next()
                    .map(|c| c.to_ascii_uppercase() as u32)
                    .unwrap_or(VK_SPACE.0 as u32)
            };
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_COMMAND_BAR_ID,
                parse_modifiers(&settings.command_bar_modifiers),
                vk,
            );
        }
        for id in 10..=25 {
            let _ = UnregisterHotKey(hwnd, id);
        }
        let ca = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        let cs = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
        let _ = RegisterHotKey(hwnd, HOTKEY_OCR_ID, ca, 'T' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_COLOR_ID, ca, 'P' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_CALC_ID, ca, 'K' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_QR_ID, ca, 'Q' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_VOICE_ID, ca, 'M' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_TILE_LEFT_ID, ca, VK_LEFT.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_TILE_RIGHT_ID, ca, VK_RIGHT.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_TILE_FILL_ID, ca, VK_RETURN.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_TILE_RESTORE_ID, ca, VK_BACK.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_MISSION_UP_ID, ca, VK_UP.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_APP_WINS_DOWN_ID, ca, VK_DOWN.0 as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_ARRANGE_R_ID, ca, 'R' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_SHOT_FULL_ID, cs, '3' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_SHOT_AREA_ID, cs, '4' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_SHOT_BAR_ID, cs, '5' as u32);
        if settings.spotlight_enabled {
            let _ = RegisterHotKey(hwnd, HOTKEY_SPOTLIGHT_ALT_ID, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32);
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
            let id = wparam.0 as i32;
            if id == HOTKEY_HIDE_SHOW_ID {
                let next = !USER_HIDDEN.load(Ordering::Relaxed);
                USER_HIDDEN.store(next, Ordering::Relaxed);
            } else if id == HOTKEY_COMMAND_BAR_ID || id == HOTKEY_SPOTLIGHT_ALT_ID || id == HOTKEY_CALC_ID {
                USER_HIDDEN.store(false, Ordering::Relaxed);
                let mut st = GLOBAL_STATE.lock().unwrap();
                let next = if id == HOTKEY_CALC_ID { true } else { !st.command_bar.active };
                st.command_bar.active = next;
                if next {
                    if id == HOTKEY_CALC_ID && !st.command_bar.query.starts_with('=') {
                        st.command_bar.query = "=".to_string();
                    }
                    st.command_bar.output = evaluate_command(&st.command_bar.query);
                    CLICK_EXPANDED.store(true, Ordering::Relaxed);
                    drop(st);
                    let _ = SetForegroundWindow(hwnd);
                } else {
                    CLICK_EXPANDED.store(false, Ordering::Relaxed);
                }
            } else {
                match id {
                    HOTKEY_OCR_ID => desktop_tools::run_screen_ocr(),
                    HOTKEY_COLOR_ID => desktop_tools::toggle_color_picker(),
                    HOTKEY_QR_ID => desktop_tools::toggle_qr_studio(),
                    HOTKEY_VOICE_ID => desktop_tools::toggle_voice_memo(),
                    HOTKEY_TILE_LEFT_ID => desktop_tools::tile_foreground_window(TileCommand::LeftHalf),
                    HOTKEY_TILE_RIGHT_ID => desktop_tools::tile_foreground_window(TileCommand::RightHalf),
                    HOTKEY_TILE_FILL_ID => desktop_tools::tile_foreground_window(TileCommand::FillScreen),
                    HOTKEY_TILE_RESTORE_ID => desktop_tools::tile_foreground_window(TileCommand::RestoreWindow),
                    HOTKEY_MISSION_UP_ID => desktop_tools::tile_foreground_window(TileCommand::MissionControl),
                    HOTKEY_APP_WINS_DOWN_ID => desktop_tools::tile_foreground_window(TileCommand::AppWindows),
                    HOTKEY_ARRANGE_R_ID => desktop_tools::tile_foreground_window(TileCommand::ArrangeGrid),
                    HOTKEY_SHOT_FULL_ID => desktop_tools::capture_screenshot(3),
                    HOTKEY_SHOT_AREA_ID => desktop_tools::capture_screenshot(4),
                    HOTKEY_SHOT_BAR_ID => desktop_tools::capture_screenshot(5),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let mut st = GLOBAL_STATE.lock().unwrap();
            if st.command_bar.active {
                if vk == VK_ESCAPE.0 {
                    st.command_bar.active = false;
                    CLICK_EXPANDED.store(false, Ordering::Relaxed);
                } else if vk == VK_BACK.0 {
                    st.command_bar.query.pop();
                    st.command_bar.output = evaluate_command(&st.command_bar.query);
                } else if vk == VK_RETURN.0 {
                    let q = st.command_bar.query.to_ascii_lowercase();
                    if q.contains("focus") || q == "25m" {
                        st.command_bar.active = false;
                        drop(st);
                        start_timer(1500, "25m Focus");
                        CLICK_EXPANDED.store(false, Ordering::Relaxed);
                        return LRESULT(0);
                    } else if q == "taskmgr" || q == "task manager" {
                        st.command_bar.active = false;
                        drop(st);
                        run_quick_tool(0);
                        collapse_overlay_now();
                        return LRESULT(0);
                    } else if q == "snip" || q == "screenshot" {
                        st.command_bar.active = false;
                        drop(st);
                        run_quick_tool(1);
                        collapse_overlay_now();
                        return LRESULT(0);
                    } else if q == "lock" || q == "lock pc" {
                        st.command_bar.active = false;
                        drop(st);
                        run_quick_tool(2);
                        collapse_overlay_now();
                        return LRESULT(0);
                    } else if !q.starts_with('=') {
                        st.command_bar.active = false;
                        let query_copy = st.command_bar.query.clone();
                        drop(st);
                        let d = current_user_data();
                        let results = crate::launcher::query_launcher(&query_copy, &d);
                        if let Some(first) = results.first() {
                            crate::launcher::execute_launcher_entry(first);
                        }
                        collapse_overlay_now();
                        return LRESULT(0);
                    }
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32);
            let mut st = GLOBAL_STATE.lock().unwrap();
            if st.command_bar.active {
                if let Some(c) = ch {
                    if !c.is_control() && st.command_bar.query.len() < 64 {
                        st.command_bar.query.push(c);
                        st.command_bar.output = evaluate_command(&st.command_bar.query);
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_RELOAD_SETTINGS => {
            reload_settings_now(hwnd);
            crate::state::bump_overlay_dirty();
            LRESULT(0)
        }
        WM_APP_TOGGLE_HIDE => {
            let next = !USER_HIDDEN.load(Ordering::Relaxed);
            USER_HIDDEN.store(next, Ordering::Relaxed);
            crate::state::bump_overlay_dirty();
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            watchers::system::on_clipboard_changed();
            crate::state::bump_overlay_dirty();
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
                crate::state::bump_overlay_dirty();
            }
            let (cx, cy) = to_content_pt(lparam);
            // Trigger native OLE Drag-Out if dragging off a Shelf file or Clipboard item
            let drag_action = {
                let mut pd = PENDING_DRAG.lock().unwrap();
                if let Some((sx, sy, act)) = *pd {
                    if (cx - sx).hypot(cy - sy) >= 8.0 {
                        *pd = None;
                        Some(act)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(act) = drag_action {
                match act {
                    HitAction::OpenShelfItem(idx) => {
                        let d = current_user_data();
                        if let Some(item) = d.shelf_items.get(idx) {
                            shelf_drop::start_drag_out_file(&item.path);
                        }
                    }
                    HitAction::CopyClip(id) => {
                        let d = current_user_data();
                        if let Some(clip) = d.clipboard_items.iter().find(|c| c.id == id) {
                            shelf_drop::start_drag_out_text(&clip.text);
                        }
                    }
                    _ => {}
                }
            }
            let cache = HIT_TARGETS_CACHE.lock().unwrap();
            let mut found_btn = None;
            let mut any_hit = false;
            for (i, t) in cache.0.iter().enumerate() {
                if cx >= t.rect.left && cx <= t.rect.right && cy >= t.rect.top && cy <= t.rect.bottom {
                    any_hit = true;
                    if matches!(
                        t.action,
                        HitAction::MediaPrev | HitAction::MediaTogglePlay | HitAction::MediaNext
                    ) {
                        found_btn = Some(i);
                    }
                    break;
                }
            }
            HOVERED_ANY.store(any_hit, Ordering::Relaxed);
            *HOVERED_BTN.lock().unwrap() = found_btn;
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            HOVERED.store(false, Ordering::Relaxed);
            HOVERED_ANY.store(false, Ordering::Relaxed);
            *HOVERED_BTN.lock().unwrap() = None;
            crate::state::bump_overlay_dirty();
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let hover_btn = HOVERED_ANY.load(Ordering::Relaxed);
            if let Ok(hc) = LoadCursorW(None, if hover_btn { IDC_HAND } else { IDC_ARROW }) {
                let _ = SetCursor(hc);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let s = current_settings();
            let expanded_now = CLICK_EXPANDED.load(Ordering::Relaxed)
                || (s.expand_on_hover && HOVERED.load(Ordering::Relaxed))
                || GLOBAL_STATE.lock().unwrap().command_bar.active;
            if !expanded_now {
                let step = if delta > 0 { 0.05 } else { -0.05 };
                crate::hardware::step_system_volume(step);
                return LRESULT(0);
            }
            let mods = renderer_v2::enabled_modules(&s);
            let cur_tab = ACTIVE_TAB.load(Ordering::Relaxed);
            let active_id = mods[cur_tab % mods.len()];
            let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (_ox, oy, _ow, _oh) = *LAST_PILL_ORIGIN.lock().unwrap();
            let in_header = (my - oy) < 42;
            let step = if delta < 0 { 1isize } else { -1isize };
            let ud = current_user_data();
            let mut st = GLOBAL_STATE.lock().unwrap();
            let max_skip = match active_id {
                "clipboard" => ud.clipboard_items.len().saturating_sub(3),
                "shelf" => {
                    if st.shelf_view_clips {
                        ud.clipboard_items.len().saturating_sub(3)
                    } else {
                        ud.shelf_items
                            .iter()
                            .filter(|it| it.stack == st.active_shelf_stack)
                            .count()
                            .saturating_sub(4)
                    }
                }
                "tasks" => ud.notes.len().saturating_sub(4),
                _ if st.show_overview_alerts => ud.notifications.len().saturating_sub(3),
                _ => 0,
            };
            let cur_scroll = match active_id {
                "clipboard" => &mut st.clip_scroll,
                "shelf" => {
                    if st.shelf_view_clips {
                        &mut st.clip_scroll
                    } else {
                        &mut st.shelf_scroll
                    }
                }
                "tasks" => &mut st.focus_scroll,
                _ if st.show_overview_alerts => &mut st.notif_scroll,
                _ => {
                    drop(st);
                    let count = mods.len().max(1);
                    if delta < 0 {
                        ACTIVE_TAB.store((cur_tab + 1) % count, Ordering::Relaxed);
                        PENDING_SLIDE_PX.store(56, Ordering::Relaxed);
                    } else if delta > 0 {
                        ACTIVE_TAB.store((cur_tab + count - 1) % count, Ordering::Relaxed);
                        PENDING_SLIDE_PX.store(-56, Ordering::Relaxed);
                    }
                    crate::state::bump_overlay_dirty();
                    return LRESULT(0);
                }
            };
            *cur_scroll = (*cur_scroll).min(max_skip);
            let at_boundary = max_skip == 0
                || in_header
                || (step < 0 && *cur_scroll == 0)
                || (step > 0 && *cur_scroll >= max_skip);
            if at_boundary {
                drop(st);
                let count = mods.len().max(1);
                if delta < 0 {
                    ACTIVE_TAB.store((cur_tab + 1) % count, Ordering::Relaxed);
                    PENDING_SLIDE_PX.store(56, Ordering::Relaxed);
                } else if delta > 0 {
                    ACTIVE_TAB.store((cur_tab + count - 1) % count, Ordering::Relaxed);
                    PENDING_SLIDE_PX.store(-56, Ordering::Relaxed);
                }
            } else {
                *cur_scroll = ((*cur_scroll as isize + step).clamp(0, max_skip as isize)) as usize;
            }
            crate::state::bump_overlay_dirty();
            LRESULT(0)
        }
        WM_MOUSEHWHEEL_MSG => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let s = current_settings();
            let expanded_now = CLICK_EXPANDED.load(Ordering::Relaxed)
                || (s.expand_on_hover && HOVERED.load(Ordering::Relaxed));
            if expanded_now && delta != 0 {
                let mods = renderer_v2::enabled_modules(&s);
                let cur_tab = ACTIVE_TAB.load(Ordering::Relaxed);
                let count = mods.len().max(1);
                if delta > 0 {
                    ACTIVE_TAB.store((cur_tab + 1) % count, Ordering::Relaxed);
                    PENDING_SLIDE_PX.store(56, Ordering::Relaxed);
                } else {
                    ACTIVE_TAB.store((cur_tab + count - 1) % count, Ordering::Relaxed);
                    PENDING_SLIDE_PX.store(-56, Ordering::Relaxed);
                }
                crate::state::bump_overlay_dirty();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (cx, cy) = to_content_pt(lparam);
            let cache = HIT_TARGETS_CACHE.lock().unwrap();
            let mut drag_hit = None;
            for t in &cache.0 {
                if cx >= t.rect.left && cx <= t.rect.right && cy >= t.rect.top && cy <= t.rect.bottom {
                    if matches!(t.action, HitAction::OpenShelfItem(_) | HitAction::CopyClip(_)) {
                        drag_hit = Some((cx, cy, t.action));
                        break;
                    }
                }
            }
            *PENDING_DRAG.lock().unwrap() = drag_hit;
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            *PENDING_DRAG.lock().unwrap() = None;
            let (cx, cy) = to_content_pt(lparam);
            let cache = HIT_TARGETS_CACHE.lock().unwrap().clone();
            let mut handled = false;
            for t in &cache.0 {
                if cx >= t.rect.left && cx <= t.rect.right && cy >= t.rect.top && cy <= t.rect.bottom {
                    handled = true;
                    match t.action {
                        HitAction::MediaTogglePlay => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.media.last_playing_at = Some(Instant::now());
                            st.media_command_queue.push(MediaCommand::TogglePlayPause);
                        }
                        HitAction::MediaNext => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.media.last_playing_at = Some(Instant::now());
                            st.media_command_queue.push(MediaCommand::Next);
                        }
                        HitAction::MediaPrev => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.media.last_playing_at = Some(Instant::now());
                            st.media_command_queue.push(MediaCommand::Previous);
                        }
                        HitAction::MediaScrub => {
                            if let Some(rc) = cache.1 {
                                let w = (rc.right - rc.left).max(1.0);
                                let ratio = ((cx - rc.left) / w).clamp(0.0, 1.0) as f64;
                                GLOBAL_STATE.lock().unwrap().media_command_queue.push(MediaCommand::SeekRatio(ratio));
                            }
                        }
                        HitAction::MediaVolDelta(delta) => {
                            crate::hardware::step_system_volume(delta);
                        }
                        HitAction::ToggleWifiRadio => {
                            crate::hardware::toggle_radio(false);
                        }
                        HitAction::ToggleBluetoothRadio => {
                            crate::hardware::toggle_radio(true);
                        }
                        HitAction::ToggleNightLight => {
                            crate::hardware::toggle_night_light();
                        }
                        HitAction::BrightnessStep(step) => {
                            let cur = GLOBAL_STATE.lock().unwrap().brightness.level as i32;
                            let next = if cur + step > 100 { 20 } else { (cur + step).clamp(10, 100) };
                            crate::hardware::set_brightness_pct(next as u8);
                        }
                        HitAction::ToggleReminder(id) => {
                            let _ = storage::toggle_reminder(id);
                            let d = storage::load_user_data();
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::LauncherRun(idx) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            let q = st.command_bar.query.clone();
                            st.command_bar.active = false;
                            drop(st);
                            let d = current_user_data();
                            let entries = crate::launcher::query_launcher(&q, &d);
                            if let Some(ent) = entries.get(idx) {
                                crate::launcher::execute_launcher_entry(ent);
                            }
                            collapse_overlay_now();
                        }
                        HitAction::SelectSource(idx) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            if let Some(src) = st.media_sources.get(idx).cloned() {
                                st.preferred_source_aumid = Some(src.aumid.clone());
                                st.media_command_queue.push(MediaCommand::SelectSource(src.aumid));
                            }
                        }
                        HitAction::SelectTab(tab) => {
                            let old = ACTIVE_TAB.swap(tab, Ordering::Relaxed);
                            if tab != old {
                                PENDING_SLIDE_PX.store(if tab > old { 48 } else { -48 }, Ordering::Relaxed);
                            }
                            GLOBAL_STATE.lock().unwrap().show_overview_alerts = false;
                        }
                        HitAction::TimerPreset(secs) => {
                            start_timer(secs, &format!("{}m Focus", secs / 60));
                        }
                        HitAction::TimerTogglePause => crate::state::toggle_timer_pause(),
                        HitAction::TimerStop => stop_timer(),
                        HitAction::OpenControl => {
                            collapse_overlay_now();
                            launch_control_center();
                        }
                        HitAction::CollapseNotch => {
                            collapse_overlay_now();
                        }
                        HitAction::ShelfStack(is_work) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.active_shelf_stack = if is_work { "Work" } else { "Temp" }.to_string();
                            st.shelf_scroll = 0;
                        }
                        HitAction::OpenShelfItem(idx) => {
                            let d = current_user_data();
                            if let Some(item) = d.shelf_items.get(idx) {
                                shelf_drop::open_shelf_file(&item.path);
                                collapse_overlay_now();
                            }
                        }
                        HitAction::RemoveShelfItem(idx) => {
                            let mut d = current_user_data();
                            if idx < d.shelf_items.len() {
                                d.shelf_items.remove(idx);
                                let _ = storage::save_user_data(&d);
                                *LIVE_USER_DATA.lock().unwrap() = Some(d);
                            }
                        }
                        HitAction::ClearShelfStack => {
                            let stack = GLOBAL_STATE.lock().unwrap().active_shelf_stack.clone();
                            let mut d = current_user_data();
                            d.shelf_items.retain(|it| it.stack != stack);
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                            GLOBAL_STATE.lock().unwrap().shelf_scroll = 0;
                        }
                        HitAction::PinClip(id) => {
                            let mut d = current_user_data();
                            if let Some(c) = d.clipboard_items.iter_mut().find(|x| x.id == id) {
                                c.pinned = !c.pinned;
                            }
                            d.clipboard_items.sort_by_key(|c| !c.pinned);
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::CopyClip(id) => {
                            let d = current_user_data();
                            if let Some(c) = d.clipboard_items.iter().find(|x| x.id == id) {
                                copy_text_to_clipboard(&c.text);
                            }
                        }
                        HitAction::ToggleClearIncludePinned => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.clipboard_include_pinned = !st.clipboard_include_pinned;
                        }
                        HitAction::ClearClipboard => {
                            let inc_pinned = GLOBAL_STATE.lock().unwrap().clipboard_include_pinned;
                            let _ = storage::clear_clipboard(inc_pinned);
                            let d = storage::load_user_data();
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                            GLOBAL_STATE.lock().unwrap().clip_scroll = 0;
                        }
                        HitAction::ToggleNote(id) => {
                            let mut d = current_user_data();
                            if let Some(n) = d.notes.iter_mut().find(|x| x.id == id) {
                                n.done = !n.done;
                            }
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::ToggleOverviewAlerts => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.show_overview_alerts = !st.show_overview_alerts;
                            st.notif_scroll = 0;
                        }
                        HitAction::DismissNotif(id) => {
                            let _ = storage::dismiss_notification(id);
                            let d = storage::load_user_data();
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::DismissActiveToast => {
                            GLOBAL_STATE.lock().unwrap().notification.until = None;
                        }
                        HitAction::ClearAllNotifs => {
                            let _ = storage::clear_notifications();
                            let d = storage::load_user_data();
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                            GLOBAL_STATE.lock().unwrap().notif_scroll = 0;
                        }
                        HitAction::ScrollList(dir) => {
                            let s = current_settings();
                            let mods = renderer_v2::enabled_modules(&s);
                            let active_id = mods[ACTIVE_TAB.load(Ordering::Relaxed) % mods.len()];
                            let ud = current_user_data();
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            if active_id == "clipboard" {
                                let max_s = ud.clipboard_items.len().saturating_sub(3);
                                st.clip_scroll = ((st.clip_scroll as i32 + dir).clamp(0, max_s as i32)) as usize;
                            } else if active_id == "shelf" {
                                let max_s = ud.shelf_items.iter().filter(|it| it.stack == st.active_shelf_stack).count().saturating_sub(4);
                                st.shelf_scroll = ((st.shelf_scroll as i32 + dir).clamp(0, max_s as i32)) as usize;
                            } else if active_id == "focus" {
                                let max_s = ud.notes.len().saturating_sub(5);
                                st.focus_scroll = ((st.focus_scroll as i32 + dir).clamp(0, max_s as i32)) as usize;
                            } else if active_id == "overview" && st.show_overview_alerts {
                                let max_s = ud.notifications.len().saturating_sub(3);
                                st.notif_scroll = ((st.notif_scroll as i32 + dir).clamp(0, max_s as i32)) as usize;
                            }
                        }
                        HitAction::LaunchQuickTool(cmd) => {
                            collapse_overlay_now();
                            run_quick_tool(cmd);
                        }
                        HitAction::ActivateTrayApp(idx) => {
                            let path_opt = GLOBAL_STATE
                                .lock()
                                .unwrap()
                                .tray_apps
                                .get(idx)
                                .map(|a| a.exe_path.clone());
                            collapse_overlay_now();
                            if let Some(p) = path_opt {
                                activate_tray_app(&p);
                            }
                        }
                        HitAction::CloseCommandBar => {
                            GLOBAL_STATE.lock().unwrap().command_bar.active = false;
                            CLICK_EXPANDED.store(false, Ordering::Relaxed);
                        }
                        HitAction::ToggleKeepAwake => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.keep_awake = !st.keep_awake;
                            let on = st.keep_awake;
                            drop(st);
                            desktop_tools::apply_keep_awake(on);
                            let mut s = current_settings();
                            s.keep_awake_enabled = on;
                            *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                            let _ = storage::save_settings(&s);
                        }
                        HitAction::ToggleMicMute => {
                            if let Some(muted) = desktop_tools::toggle_mic_mute() {
                                GLOBAL_STATE.lock().unwrap().mic_muted = muted;
                                desktop_tools::push_lumora_toast(
                                    if muted { "Microphone Muted" } else { "Microphone Live" },
                                    "Toggled default communications input.",
                                );
                            }
                        }
                        HitAction::QuickLookShelf(idx) => {
                            let d = current_user_data();
                            if let Some(item) = d.shelf_items.get(idx) {
                                desktop_tools::open_quick_look(std::path::PathBuf::from(&item.path));
                            }
                        }
                        HitAction::BeamShelfQr(idx) => {
                            let d = current_user_data();
                            if let Some(item) = d.shelf_items.get(idx) {
                                if let Some((url, mat)) = desktop_tools::get_or_start_beam_qr(std::path::Path::new(&item.path)) {
                                    GLOBAL_STATE.lock().unwrap().active_beam_qr = Some((url, mat.size, mat.modules));
                                }
                            }
                        }
                        HitAction::CloseBeamQr => {
                            GLOBAL_STATE.lock().unwrap().active_beam_qr = None;
                        }
                        HitAction::LaunchWebSite(idx) => {
                            let d = current_user_data();
                            if let Some(site) = d.pinned_sites.get(idx) {
                                let w: Vec<u16> = OsStr::new(&site.url).encode_wide().chain(Some(0)).collect();
                                let _ = windows::Win32::UI::Shell::ShellExecuteW(None, None, PCWSTR(w.as_ptr()), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOW);
                                collapse_overlay_now();
                            }
                        }
                        HitAction::SaveWindowLayoutNow => {
                            desktop_tools::capture_current_window_layout("Workspace");
                            let d = storage::load_user_data();
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                            desktop_tools::push_lumora_toast("Window Layout Saved", "Captured all open window positions.");
                        }
                        HitAction::RestoreWindowLayout(idx) => {
                            let d = current_user_data();
                            if let Some(preset) = d.window_layouts.get(idx) {
                                desktop_tools::restore_window_layout(preset);
                            }
                        }
                        HitAction::ShuffleWallpaper => {
                            let paths = lumora_core::wallpapers::ensure_bundled_wallpapers();
                            if !paths.is_empty() {
                                let mut s = current_settings();
                                let idx = lumora_core::wallpapers::WALLPAPERS
                                    .iter()
                                    .position(|w| w.id == s.active_wallpaper_id)
                                    .map(|i| (i + 1) % lumora_core::wallpapers::WALLPAPERS.len())
                                    .unwrap_or(0);
                                if let Some(p) = paths.get(idx) {
                                    lumora_core::wallpapers::apply_desktop_wallpaper(p);
                                }
                                if let Some(w) = lumora_core::wallpapers::WALLPAPERS.get(idx) {
                                    s.active_wallpaper_id = w.id.to_string();
                                }
                                *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                                let _ = storage::save_settings(&s);
                            }
                        }
                        HitAction::RunDesktopTool(cmd) => {
                            collapse_overlay_now();
                            match cmd {
                                0 => desktop_tools::run_screen_ocr(),
                                1 => desktop_tools::toggle_color_picker(),
                                3 => desktop_tools::toggle_qr_studio(),
                                4 => desktop_tools::toggle_voice_memo(),
                                5 => desktop_tools::capture_screenshot(3),
                                6 => desktop_tools::capture_screenshot(4),
                                7 => crate::launchpad::toggle(),
                                8 => desktop_tools::tile_foreground_window(TileCommand::ArrangeGrid),
                                _ => {}
                            }
                        }
                        HitAction::ToggleWindowsTheme => {
                            let mut s = current_settings();
                            let next_t = if lumora_core::find_theme(&s.theme_preset).map(|p| p.is_light).unwrap_or(false) { "lumora-obsidian" } else { "porcelain" };
                            s.apply_theme_preset(next_t);
                            *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                            let _ = storage::save_settings(&s);
                        }
                        HitAction::PrevPage => {
                            let s = current_settings();
                            let count = renderer_v2::enabled_modules(&s).len().max(1);
                            let cur = ACTIVE_TAB.load(Ordering::Relaxed);
                            ACTIVE_TAB.store((cur + count - 1) % count, Ordering::Relaxed);
                            PENDING_SLIDE_PX.store(-56, Ordering::Relaxed);
                            GLOBAL_STATE.lock().unwrap().show_overview_alerts = false;
                        }
                        HitAction::NextPage => {
                            let s = current_settings();
                            let count = renderer_v2::enabled_modules(&s).len().max(1);
                            let cur = ACTIVE_TAB.load(Ordering::Relaxed);
                            ACTIVE_TAB.store((cur + 1) % count, Ordering::Relaxed);
                            PENDING_SLIDE_PX.store(56, Ordering::Relaxed);
                            GLOBAL_STATE.lock().unwrap().show_overview_alerts = false;
                        }
                        HitAction::ToggleHomeWorkMode => {
                            let mut s = current_settings();
                            s.home_work_mode = !s.home_work_mode;
                            *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                            let _ = storage::save_settings(&s);
                        }
                        HitAction::ToggleRetroCassette => {
                            let mut s = current_settings();
                            s.retro_cassette_mode = !s.retro_cassette_mode;
                            *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                            let _ = storage::save_settings(&s);
                        }
                        HitAction::ToggleNotchLightMode => {
                            let mut s = current_settings();
                            s.notch_light_mode = !s.notch_light_mode;
                            *LIVE_SETTINGS.lock().unwrap() = Some(s.clone());
                            let _ = storage::save_settings(&s);
                        }
                        HitAction::AddWaterMl(add) => {
                            let mut d = current_user_data();
                            d.water_log.ml = ((d.water_log.ml as i32 + add).max(0) as u32).min(10_000);
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::ResetWater => {
                            let mut d = current_user_data();
                            d.water_log.ml = 0;
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::SetFocusMode(m) => {
                            GLOBAL_STATE.lock().unwrap().focus_mode = m;
                        }
                        HitAction::SetFocusMinutes(mins) => {
                            GLOBAL_STATE.lock().unwrap().focus_blocks_mins = mins.clamp(5, 60);
                        }
                        HitAction::StopwatchToggle => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.stopwatch_running = !st.stopwatch_running;
                        }
                        HitAction::StopwatchReset => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.stopwatch_running = false;
                            st.stopwatch_sec = 0.0;
                        }
                        HitAction::SetClipFilter(f) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.clip_filter = f;
                            st.clip_scroll = 0;
                        }
                        HitAction::SetShelfViewClips(clips) => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.shelf_view_clips = clips;
                            st.clip_scroll = 0;
                            st.shelf_scroll = 0;
                        }
                        HitAction::ToggleFinanceType => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.finance_is_income = !st.finance_is_income;
                        }
                        HitAction::LogFinancePreset(idx) => {
                            let is_inc = GLOBAL_STATE.lock().unwrap().finance_is_income;
                            let (cat, amt) = if is_inc {
                                [("Freelance", 50.0), ("Bonus", 100.0), ("Refund", 20.0), ("Sale", 40.0)][idx % 4]
                            } else {
                                [("Coffee", 5.0), ("Lunch", 14.0), ("Fuel", 30.0), ("Transit", 8.0)][idx % 4]
                            };
                            let now_u = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                            let mut d = current_user_data();
                            let nid = d.finance.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                            d.finance.entries.push(lumora_core::FinanceEntry {
                                id: nid,
                                is_income: is_inc,
                                amount: amt,
                                category: cat.to_string(),
                                account: "Main space".to_string(),
                                note: format!("Quick {cat}"),
                                date_label: "Today".to_string(),
                                timestamp_unix: now_u,
                            });
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::ClearFinance => {
                            let mut d = current_user_data();
                            d.finance.entries.clear();
                            let _ = storage::save_user_data(&d);
                            *LIVE_USER_DATA.lock().unwrap() = Some(d);
                        }
                        HitAction::ToggleTransferMode => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.transfer_send_mode = !st.transfer_send_mode;
                        }
                        HitAction::OpenAskCommandBar => {
                            let mut st = GLOBAL_STATE.lock().unwrap();
                            st.command_bar.active = true;
                            st.command_bar.output = evaluate_command(&st.command_bar.query);
                            drop(st);
                            let _ = SetForegroundWindow(hwnd);
                        }
                    }
                    crate::state::bump_overlay_dirty();
                    break;
                }
            }
            if !handled {
                let s = current_settings();
                if !s.expand_on_hover {
                    let next = !CLICK_EXPANDED.load(Ordering::Relaxed);
                    CLICK_EXPANDED.store(next, Ordering::Relaxed);
                }
            }
            crate::state::bump_overlay_dirty();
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
            let _ = UnregisterHotKey(hwnd, HOTKEY_COMMAND_BAR_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

static MENU_REQUESTED: AtomicBool = AtomicBool::new(false);
static PENDING_SLIDE_PX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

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
        CMD_SHAPE_LINE => {
            settings.shape_style = ShapeStyle::Line;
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

fn target_dimensions(
    kind: IslandKind,
    expanded: bool,
    settings: &Settings,
    state: &crate::state::SharedState,
) -> (f32, f32) {
    let has_privacy = settings.privacy_dots
        && ((settings.privacy_dots_mic && state.privacy.mic_active)
            || (settings.privacy_dots_cam && state.privacy.cam_active));
    let has_speed = settings.show_speed_in_pill && state.hardware.net_down_kbps >= 1.0;
    let extra_w = (if has_privacy { 24.0 } else { 0.0 }) + (if has_speed { 36.0 } else { 0.0 });

    match kind {
        IslandKind::Idle => {
            if state.command_bar.active {
                (604.0, 236.0)
            } else if expanded {
                (604.0, 232.0)
            } else if settings.shape_style == ShapeStyle::Line
                || (settings.auto_slim_maximized && state.is_maximized_window)
            {
                (184.0, 8.0)
            } else {
                (238.0 + extra_w, 34.0)
            }
        }
        IslandKind::ParkedShelf => (310.0, 38.0),
        IslandKind::Media => {
            if expanded {
                (604.0, 232.0)
            } else {
                (260.0 + if has_privacy { 26.0 } else { 0.0 }, 36.0)
            }
        }
        IslandKind::Notification => (396.0, 68.0),
        IslandKind::Volume | IslandKind::Brightness | IslandKind::Battery => (270.0, 38.0),
        IslandKind::Clipboard => (320.0, 42.0),
        IslandKind::Bluetooth => (295.0, 38.0),
        IslandKind::CapsLock | IslandKind::DoNotDisturb => (268.0, 34.0),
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
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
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

        // Register clipboard listener, COM drag-drop wake target, and native watcher threads
        shelf_drop::register_notch_drop_target(hwnd);
        watchers::start_all_watchers(hwnd);
        updater_ui::spawn_background_update_check();

        // Spawn lightweight event listener thread for cross-process settings/data reload & visibility toggle
        spawn_ipc_listener(hwnd);

        let _ = SetTimer(hwnd, RENDER_TIMER_ID, 250, None);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut spring_w = SpringValue::new(238.0);
        let mut spring_h = SpringValue::new(34.0);
        let mut spring_opacity = SpringValue::new(1.0);
        let mut spring_slide = SpringValue::new(0.0);
        let start_time = Instant::now();
        let mut last_tick = start_time;
        let mut last_render_at = start_time - Duration::from_secs(5);
        let mut last_render_gen = 0u64;
        let mut last_trim_at = start_time - Duration::from_secs(13);
        let mut outside_since: Option<Instant> = None;
        let mut last_topmost = true;
        let mut last_privacy_shield = settings.privacy_shield;
        let _ = SetWindowDisplayAffinity(
            hwnd,
            WINDOW_DISPLAY_AFFINITY(if last_privacy_shield { 0x11 } else { 0x0 }),
        );
        let mut msg = MSG::default();
        trim_working_set();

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
                crate::state::bump_overlay_dirty();
            }

            let now = Instant::now();
            let dt = (now - last_tick).as_secs_f32().clamp(0.001, 0.05);
            last_tick = now;
            tick_timer(dt);
            {
                let mut sw_guard = GLOBAL_STATE.lock().unwrap();
                if sw_guard.stopwatch_running {
                    sw_guard.stopwatch_sec += dt as f64;
                }
            }

            let user_data = current_user_data();
            let mut settings = user_data.settings.clone();
            let mon = monitor::resolve_target_monitor(settings.target_monitor);
            let scale = settings.size_scale * if settings.auto_dpi_scale { mon.dpi_scale } else { 1.0 };
            *LAST_SCALE.lock().unwrap() = scale;

            if settings.privacy_shield != last_privacy_shield {
                last_privacy_shield = settings.privacy_shield;
                let _ = SetWindowDisplayAffinity(
                    hwnd,
                    WINDOW_DISPLAY_AFFINITY(if last_privacy_shield { 0x11 } else { 0x0 }),
                );
            }

            let fullscreen_active = monitor::is_fullscreen_active_on_monitor(hwnd, mon.hmonitor);
            let fullscreen_hide = settings.auto_hide_fullscreen && fullscreen_active;
            if !fullscreen_hide && settings.auto_profile_games && fullscreen_active {
                settings.shape_style = ShapeStyle::Line;
            }
            let hidden = !settings.enabled || USER_HIDDEN.load(Ordering::Relaxed) || fullscreen_hide;

            // Never unhide on hover when user explicitly hid via Ctrl+Alt+D
            let mut cursor_unhide = false;
            if hidden
                && settings.enabled
                && !USER_HIDDEN.load(Ordering::Relaxed)
                && !fullscreen_hide
                && settings.unhide_on_hover
            {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let (ox, oy, ow, oh) = *LAST_PILL_ORIGIN.lock().unwrap();
                    if pt.x >= ox && pt.x <= ox + ow as i32 && pt.y >= oy && pt.y <= oy + (oh as i32).max(24) {
                        cursor_unhide = true;
                    }
                }
            }

            let mut state_snapshot = GLOBAL_STATE.lock().unwrap().clone();
            let kind = choose_active_kind(&state_snapshot, &settings, now);
            let drag_woken = DRAG_WOKEN.load(Ordering::Relaxed);
            if drag_woken {
                let mods = renderer_v2::enabled_modules(&settings);
                if let Some(pos) = mods.iter().position(|m| *m == "shelf") {
                    ACTIVE_TAB.store(pos, Ordering::Relaxed);
                }
            }
            let expanded = drag_woken
                || state_snapshot.command_bar.active
                || CLICK_EXPANDED.load(Ordering::Relaxed)
                || (settings.expand_on_hover && HOVERED.load(Ordering::Relaxed))
                || (settings.media_auto_expand && kind == IslandKind::Media && state_snapshot.media.is_playing);

            // Auto-collapse watchdog: clears stale hover/click expand if cursor stays outside > 360ms
            if expanded && !drag_woken && !state_snapshot.command_bar.active {
                let mut pt = POINT::default();
                let is_inside = if GetCursorPos(&mut pt).is_ok() {
                    let (ox, oy, ow, oh) = *LAST_PILL_ORIGIN.lock().unwrap();
                    let pad = 10;
                    pt.x >= ox - pad
                        && pt.x <= ox + ow as i32 + pad
                        && pt.y >= oy - pad
                        && pt.y <= oy + oh as i32 + pad
                } else {
                    false
                };
                if is_inside {
                    outside_since = None;
                } else {
                    let started_out = *outside_since.get_or_insert(now);
                    if now.saturating_duration_since(started_out) >= Duration::from_millis(360) {
                        collapse_overlay_now();
                        outside_since = None;
                    }
                }
            } else {
                outside_since = None;
            }

            let (tw, th) = target_dimensions(kind, expanded, &settings, &state_snapshot);
            spring_w.target = tw;
            spring_h.target = th;
            spring_opacity.target = if hidden && !cursor_unhide { 0.0 } else { 1.0 };
            if fullscreen_hide {
                spring_opacity.value = 0.0;
                spring_opacity.velocity = 0.0;
            }

            let (stiffness, damping) = spring_params(settings.animation_style, settings.animation_speed);
            spring_w.step(dt, stiffness, damping);
            spring_h.step(dt, stiffness, damping);
            spring_opacity.step(dt, stiffness * 1.1, damping * 1.1);
            let slide_nudge = PENDING_SLIDE_PX.swap(0, Ordering::Relaxed);
            if slide_nudge != 0 {
                spring_slide.value = slide_nudge as f32;
            }
            spring_slide.step(dt, stiffness * 1.15, damping * 1.05);
            if !spring_slide.is_settled() {
                state_snapshot.tab_slide_offset = spring_slide.value;
            } else {
                state_snapshot.tab_slide_offset = 0.0;
            }

            let pw = spring_w.value.max(80.0);
            let ph = spring_h.value.max(7.0);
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

            let is_notch = matches!(settings.shape_style, ShapeStyle::Notch | ShapeStyle::Line)
                && !settings.position.is_bottom();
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

            let base_corner_r = match settings.shape_style {
                ShapeStyle::Win11 => 14.0,
                ShapeStyle::Line => (ph * 0.45).min(18.0),
                ShapeStyle::Notch => (ph * 0.42).min(24.0),
                ShapeStyle::Pill => (ph * 0.5).min(28.0),
            };
            let corner_r = (base_corner_r * scale).round() as i32;
            let animating_now = !spring_w.is_settled()
                || !spring_h.is_settled()
                || !spring_opacity.is_settled()
                || !spring_slide.is_settled()
                || (kind == IslandKind::Media && state_snapshot.media.is_playing)
                || state_snapshot.stopwatch_running
                || state_snapshot.timer.running
                || (settings.edge_light_mode != lumora_core::EdgeLightMode::Off && expanded);
            let cur_dirty = crate::state::OVERLAY_DIRTY_GEN.load(Ordering::Relaxed);
            let idle_interval = Duration::from_millis(if settings.show_seconds { 900 } else { 1000 });
            let needs_redraw = animating_now
                || cur_dirty != last_render_gen
                || last_render_at.elapsed() >= idle_interval;

            if needs_redraw {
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
                    &user_data,
                    now,
                    (now - start_time).as_secs_f64(),
                );

                {
                    let mut cache = HIT_TARGETS_CACHE.lock().unwrap();
                    cache.0.clone_from(&renderer.hit_targets);
                    cache.1 = renderer.last_scrubber_rect;
                }
                last_render_gen = cur_dirty;
                last_render_at = now;
            } else if last_trim_at.elapsed() >= Duration::from_secs(15) {
                last_trim_at = now;
                trim_working_set();
            }

            let frame_ms = if animating_now {
                if settings.target_fps > 0 {
                    (1000 / settings.target_fps.clamp(24, 144)) as u64
                } else {
                    8
                }
            } else {
                80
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
        let data_wide: Vec<u16> = OsStr::new(DATA_CHANGED_EVENT_NAME)
            .encode_wide()
            .chain(Some(0))
            .collect();
        let toggle_wide: Vec<u16> = OsStr::new(TOGGLE_VISIBILITY_EVENT_NAME)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let reload_ev = CreateEventW(None, false, false, PCWSTR(reload_wide.as_ptr())).ok();
        let data_ev = CreateEventW(None, false, false, PCWSTR(data_wide.as_ptr())).ok();
        let toggle_ev = CreateEventW(None, false, false, PCWSTR(toggle_wide.as_ptr())).ok();

        loop {
            if let Some(ev) = reload_ev {
                if WaitForSingleObject(ev, 60) == windows::Win32::Foundation::WAIT_OBJECT_0 {
                    let target = HWND(hwnd_raw as *mut std::ffi::c_void);
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        WM_APP_RELOAD_SETTINGS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            if let Some(ev) = data_ev {
                if WaitForSingleObject(ev, 20) == windows::Win32::Foundation::WAIT_OBJECT_0 {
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

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn K32EmptyWorkingSet(hProcess: *mut std::ffi::c_void) -> i32;
}

pub(crate) fn trim_working_set() {
    #[cfg(windows)]
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}
