//! Multi-edge Floating Liquid Glass Dock with Left/Right live widget slots, interactive widget
//! popovers, hover window previews, Launchpad trigger, App Groups, Drag-to-Pin, Profiles & Taskbar guard.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{
    DockEdge, DockPinnedApp, ResolvedThemeColors, RgbaColor, Settings,
    live_data::LiveWidgetsSnapshot, storage, wallpapers, widgets,
};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1DCRenderTarget,
    ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LWIN, VK_RWIN};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    EnumWindows, FindWindowW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowTextW,
    GetWindowThreadProcessId, HWND_TOPMOST, IDC_HAND, IsIconic, IsWindowVisible, IsZoomed,
    LoadCursorW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WM_DESTROY, WM_DROPFILES, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::desktop_tools::{self, TileCommand};
use crate::glass::{d2d, draw_liquid_glass_panel, wallpaper_refraction_accent};
use crate::state::GLOBAL_STATE;
use crate::tray::launch_control_center;
use crate::watchers::should_stop;

static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
enum DockHitAction {
    LaunchLaunchpad,
    ActivateApp { hwnd_isize: isize, target: String, label: String },
    ToggleWidgetPopover(String),
    PopoverCmd(String),
    ClosePopover,
}

#[derive(Debug, Clone)]
struct DockEntry {
    label: String,
    badge: String,
    target: String,
    hwnd_isize: isize,
    running: bool,
    color: RgbaColor,
    open_windows: Vec<(isize, String)>,
}

static DOCK_HITS: Mutex<Vec<(D2D_RECT_F, DockHitAction)>> = Mutex::new(Vec::new());
static DOCK_POPOVER: Mutex<Option<String>> = Mutex::new(None);

pub fn spawn() {
    std::thread::spawn(dock_thread);
}

pub fn restore_windows_taskbar() {
    if !TASKBAR_HIDDEN.swap(false, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let tray: Vec<u16> = OsStr::new("Shell_TrayWnd").encode_wide().chain(Some(0)).collect();
        if let Ok(hwnd) = FindWindowW(PCWSTR(tray.as_ptr()), PCWSTR::null()) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }
        let sec: Vec<u16> = OsStr::new("Shell_SecondaryTrayWnd")
            .encode_wide()
            .chain(Some(0))
            .collect();
        if let Ok(hwnd) = FindWindowW(PCWSTR(sec.as_ptr()), PCWSTR::null()) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }
    }
}

fn set_windows_taskbar_hidden(hide: bool) {
    if hide == TASKBAR_HIDDEN.load(Ordering::Relaxed) {
        return;
    }
    if !hide {
        restore_windows_taskbar();
        return;
    }
    TASKBAR_HIDDEN.store(true, Ordering::SeqCst);
    unsafe {
        let tray: Vec<u16> = OsStr::new("Shell_TrayWnd").encode_wide().chain(Some(0)).collect();
        if let Ok(hwnd) = FindWindowW(PCWSTR(tray.as_ptr()), PCWSTR::null()) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        let sec: Vec<u16> = OsStr::new("Shell_SecondaryTrayWnd")
            .encode_wide()
            .chain(Some(0))
            .collect();
        if let Ok(hwnd) = FindWindowW(PCWSTR(sec.as_ptr()), PCWSTR::null()) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

struct DockRenderer {
    _d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    dc_target: ID2D1DCRenderTarget,
    rt: ID2D1RenderTarget,
    mem_dc: HDC,
    bmp: HBITMAP,
    w: i32,
    h: i32,
}

impl DockRenderer {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let dc_target = d2d.CreateDCRenderTarget(&props)?;
            let rt: ID2D1RenderTarget = dc_target.cast()?;
            let mem_dc = CreateCompatibleDC(None);
            Ok(Self {
                _d2d: d2d,
                dwrite,
                dc_target,
                rt,
                mem_dc,
                bmp: HBITMAP::default(),
                w: 0,
                h: 0,
            })
        }
    }

    fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.w == w && self.h == h && !self.bmp.0.is_null() {
            return true;
        }
        unsafe {
            if !self.bmp.0.is_null() {
                let _ = DeleteObject(self.bmp);
                self.bmp = HBITMAP::default();
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                SelectObject(self.mem_dc, bmp);
                self.bmp = bmp;
                self.w = w;
                self.h = h;
                let rc = RECT { left: 0, top: 0, right: w, bottom: h };
                return self.dc_target.BindDC(self.mem_dc, &rc).is_ok();
            }
        }
        false
    }

    fn text_fmt(&self, family: &str, size: f32, bold: bool, align: i32) -> windows::core::Result<IDWriteTextFormat> {
        let fam: Vec<u16> = OsStr::new(if family.trim().is_empty() { "Segoe UI Variable Display" } else { family.trim() })
            .encode_wide()
            .chain(Some(0))
            .collect();
        let loc: Vec<u16> = OsStr::new("en-US").encode_wide().chain(Some(0)).collect();
        unsafe {
            let fmt = self.dwrite.CreateTextFormat(
                PCWSTR(fam.as_ptr()),
                None,
                if bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_SEMI_BOLD },
                DWRITE_FONT_STYLE_NORMAL,
                windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(loc.as_ptr()),
            )?;
            let _ = fmt.SetTextAlignment(if align == 1 { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING });
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            Ok(fmt)
        }
    }
}

impl Drop for DockRenderer {
    fn drop(&mut self) {
        unsafe {
            if !self.bmp.0.is_null() {
                let _ = DeleteObject(self.bmp);
            }
            if !self.mem_dc.0.is_null() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

fn palette_color_for(name: &str) -> RgbaColor {
    let h = name.bytes().fold(17u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    match h % 5 {
        0 => RgbaColor::new(0.08, 0.38, 0.88, 1.0),
        1 => RgbaColor::new(0.18, 0.82, 0.96, 1.0),
        2 => RgbaColor::new(0.32, 0.54, 0.96, 1.0),
        3 => RgbaColor::new(0.14, 0.72, 0.56, 1.0),
        _ => RgbaColor::new(0.45, 0.40, 0.92, 1.0),
    }
}

fn collect_dock_entries(settings: &Settings) -> Vec<DockEntry> {
    let mut entries = Vec::new();
    for p in &settings.dock_pinned_apps {
        let badge: String = p
            .name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        entries.push(DockEntry {
            label: p.name.clone(),
            badge: if badge.is_empty() { "AP".to_string() } else { badge },
            target: p.target.clone(),
            hwnd_isize: 0,
            running: false,
            color: palette_color_for(&p.name),
            open_windows: Vec::new(),
        });
    }

    unsafe extern "system" fn enum_win(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<(isize, String)>);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut tbuf = [0u16; 96];
        let len = GetWindowTextW(hwnd, &mut tbuf);
        if len <= 1 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&tbuf[..len as usize]).trim().to_string();
        if title.is_empty() || title == "Program Manager" || title.contains("Lumora") {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return BOOL(1);
        }
        list.push((hwnd.0 as isize, title));
        BOOL(1)
    }

    let mut wins: Vec<(isize, String)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_win), LPARAM(&mut wins as *mut _ as isize));
    }

    for (h_isize, title) in wins.into_iter().take(10) {
        let lower = title.to_ascii_lowercase();
        let matched = entries.iter_mut().find(|e| {
            let nl = e.label.to_ascii_lowercase();
            lower.contains(&nl)
                || (nl == "browser" && (lower.contains("edge") || lower.contains("chrome")))
                || (nl == "files" && lower.contains("explorer"))
        });
        if let Some(m) = matched {
            m.running = true;
            if m.hwnd_isize == 0 {
                m.hwnd_isize = h_isize;
            }
            m.open_windows.push((h_isize, title));
        } else {
            let short = title.split(" - ").last().unwrap_or(&title);
            let badge: String = short
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();
            entries.push(DockEntry {
                label: short.chars().take(18).collect(),
                badge: if badge.is_empty() { "WN".to_string() } else { badge },
                target: String::new(),
                hwnd_isize: h_isize,
                running: true,
                color: palette_color_for(short),
                open_windows: vec![(h_isize, title)],
            });
        }
    }
    entries
}

fn live_widget_summary(
    widget_id: &str,
    settings: &Settings,
    live: &LiveWidgetsSnapshot,
) -> (&'static str, String) {
    let label = widgets::find_widget(widget_id).map(|w| w.name).unwrap_or("Widget");
    let st_shared = GLOBAL_STATE.lock().unwrap();
    let val = match widget_id {
        "clock" | "flip-clock" | "coral-clock" | "segment-clock" => {
            let tm = unsafe { GetLocalTime() };
            let h12 = if tm.wHour % 12 == 0 { 12 } else { tm.wHour % 12 };
            let ampm = if tm.wHour >= 12 { "PM" } else { "AM" };
            format!("{h12}:{:02} {ampm}", tm.wMinute)
        }
        "clock-weather" => {
            let tm = unsafe { GetLocalTime() };
            format!("{:02}:{:02} · {:.0}°C", tm.wHour, tm.wMinute, live.weather_temp_c)
        }
        "weather" | "conditions" => {
            if live.weather_cond.is_empty() {
                "22°C Mild".to_string()
            } else {
                format!("{:.0}°C {}", live.weather_temp_c, live.weather_cond)
            }
        }
        "cpu" => format!("CPU {:.0}%", st_shared.hardware.cpu_percent),
        "ram" => format!("RAM {:.0}%", st_shared.hardware.ram_percent),
        "system-stats" => format!("C:{:.0}% R:{:.0}%", st_shared.hardware.cpu_percent, st_shared.hardware.ram_percent),
        "network" => format!("↓{:.0} KB/s", st_shared.hardware.net_down_kbps),
        "battery" | "battery-ring" | "battery-core" | "battery-dots" | "battery-gauge" => {
            let ch = if st_shared.battery.charging { "+" } else { "" };
            format!("{}%{ch}", st_shared.battery.percent)
        }
        "now-playing" | "now-playing-compact" | "now-playing-mini" => {
            if st_shared.media.active && !st_shared.media.title.is_empty() {
                st_shared.media.title.chars().take(16).collect()
            } else {
                "Idle Media".to_string()
            }
        }
        "microphone" => {
            if st_shared.privacy.mic_active { "Mic LIVE".to_string() } else { "Mic Quiet".to_string() }
        }
        "pomodoro" => {
            if st_shared.timer.running {
                let s = st_shared.timer.remaining_sec.ceil() as u64;
                format!("Focus {:02}:{:02}", s / 60, s % 60)
            } else {
                format!("Focus {}:00", settings.pomodoro_work_mins)
            }
        }
        "ai-limits" => format!("C:{} · X:{}", live.claude_sessions, live.codex_sessions),
        "claude-usage" => format!("{} sess", live.claude_sessions),
        "chatgpt-usage" => format!("{} sess", live.codex_sessions),
        "currency" => {
            if live.fx_rate_label.is_empty() { format!("{}/{}", settings.currency_base, settings.currency_target) } else { live.fx_rate_label.clone() }
        }
        "crypto" => if live.btc_usd.is_empty() { "BTC Live".to_string() } else { format!("BTC {}", live.btc_usd) },
        "github-activity" | "github" => {
            if live.github_summary.is_empty() { "Set GitHub".to_string() } else { format!("{}d streak", live.github_streak_days) }
        }
        "notes" => "Scratchpad".to_string(),
        "todos" => "Focus List".to_string(),
        "window-layouts" => "Layouts".to_string(),
        "wallpaper" => settings.active_wallpaper_id.clone(),
        "day-progress" => {
            let tm = unsafe { GetLocalTime() };
            let pct = ((tm.wHour as f32 * 60.0 + tm.wMinute as f32) / 1440.0) * 100.0;
            format!("Day {:.0}%", pct)
        }
        _ => live.connector_values.get(widget_id).cloned().unwrap_or_else(|| "Ready".to_string()),
    };
    (label, val)
}

fn dock_thread() {
    let class_name: Vec<u16> = OsStr::new("LumoraGlassDockClass")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let title: Vec<u16> = OsStr::new("Lumora Glass Dock")
        .encode_wide()
        .chain(Some(0))
        .collect();

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dock_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            400,
            96,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };
        DragAcceptFiles(hwnd, true);
        SetTimer(hwnd, 77, 250, None);
        let mut renderer: Option<DockRenderer> = None;
        let mut visible = false;
        let mut tick = 0u64;
        let mut cached_settings = storage::load_settings();
        let mut last_settings_mtime = std::fs::metadata(storage::settings_path()).and_then(|m| m.modified()).ok();
        let mut cached_entries: Vec<DockEntry> = Vec::new();
        let mut cached_live = storage::load_live_widgets_snapshot();
        let mut last_idle_draw = Instant::now() - Duration::from_secs(5);
        let mut msg = MSG::default();
        let mut win19_cool = Instant::now() - Duration::from_secs(2);

        while !should_stop() {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if tick % 4 == 0 {
                let mtime = std::fs::metadata(storage::settings_path()).and_then(|m| m.modified()).ok();
                if mtime != last_settings_mtime {
                    last_settings_mtime = mtime;
                    cached_settings = storage::load_settings();
                }
            }
            let settings = cached_settings.clone();
            if !settings.dock_enabled {
                set_windows_taskbar_hidden(false);
                if visible {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                }
                if renderer.is_some() {
                    renderer = None;
                    crate::window::trim_working_set();
                }
                tick = tick.wrapping_add(1);
                std::thread::sleep(Duration::from_millis(380));
                continue;
            }
            if renderer.is_none() {
                renderer = DockRenderer::new().ok();
                last_idle_draw = Instant::now() - Duration::from_secs(5);
            }

            // Win + 1..9 quick app launch
            let win_down = ((GetAsyncKeyState(VK_LWIN.0 as i32) | GetAsyncKeyState(VK_RWIN.0 as i32)) as u16 & 0x8000) != 0;
            if win_down && win19_cool.elapsed() > Duration::from_millis(320) {
                for slot in 0..9usize {
                    let vk = 0x31 + slot as i32; // '1'..'9'
                    if (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 {
                        win19_cool = Instant::now();
                        if let Some(ent) = cached_entries.get(slot) {
                            activate_dock_entry(ent.hwnd_isize, &ent.target, &ent.label);
                        }
                        break;
                    }
                }
            }

            // Auto-hide during maximized games/fullscreen when taskbar replace or auto-hide active
            let fg_max = {
                let fg = GetForegroundWindow();
                !fg.0.is_null() && IsZoomed(fg).as_bool() && settings.auto_hide_fullscreen
            };

            set_windows_taskbar_hidden(settings.dock_replace_taskbar && !fg_max);
            if tick % 14 == 0 {
                cached_entries = collect_dock_entries(&settings);
                cached_live = storage::load_live_widgets_snapshot();
            }
            tick = tick.wrapping_add(1);

            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let near_edge = match settings.dock_edge {
                DockEdge::Bottom => pt.y >= sh - 86,
                DockEdge::Left => pt.x <= 86,
                DockEdge::Right => pt.x >= sw - 86,
            };
            if (settings.dock_auto_hide || fg_max) && !near_edge && DOCK_POPOVER.lock().unwrap().is_none() {
                if visible {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                }
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }

            let icon_base = settings.dock_size.clamp(36.0, 62.0);
            let gap = 9.0f32;
            let show_wids = settings.dock_show_widgets && !settings.dock_only_apps_pill;
            let lw_count = if show_wids { settings.dock_left_widgets.len().min(3) } else { 0 };
            let rw_count = if show_wids { settings.dock_right_widgets.len().min(3) } else { 0 };
            let wid_w = 104.0f32;
            let app_count = (cached_entries.len() + 1).max(1); // +1 Launchpad grid icon

            let has_popover = DOCK_POPOVER.lock().unwrap().is_some();
            let pop_extra_h = if has_popover { 210 } else { 0 };

            let (win_w, win_h, win_x, win_y) = match settings.dock_edge {
                DockEdge::Bottom => {
                    let apps_w = (app_count as f32) * (icon_base + gap);
                    let wids_w = ((lw_count + rw_count) as f32) * (wid_w + 8.0) + if lw_count + rw_count > 0 { 24.0 } else { 0.0 };
                    let w = (apps_w + wids_w + 110.0).ceil().max(if settings.dock_module_style { 460.0 } else { 420.0 }).min(sw as f32 - 24.0) as i32;
                    let two_tier_h = if settings.dock_module_style { 32 } else { 0 };
                    let h = (icon_base * 1.8 + 44.0).ceil() as i32 + two_tier_h + pop_extra_h;
                    let bottom_margin = if settings.dock_replace_taskbar { 10 } else { 54 };
                    (w, h, (sw - w) / 2, sh - h - bottom_margin)
                }
                DockEdge::Left | DockEdge::Right => {
                    let vertical_items = app_count.min(10) as f32;
                    let h = (vertical_items * (icon_base + 8.0) + 48.0).ceil().min(sh as f32 - 80.0) as i32;
                    let w = (icon_base + 34.0 + if has_popover { 280.0 } else { 0.0 }).ceil() as i32;
                    let x = if settings.dock_edge == DockEdge::Left { 12 } else { sw - w - 12 };
                    (w, h, x, (sh - h) / 2)
                }
            };

            let local_mx = (pt.x - win_x) as f32;
            let local_my = (pt.y - win_y) as f32;
            let inside = local_mx >= 0.0 && local_mx <= win_w as f32 && local_my >= 0.0 && local_my <= win_h as f32;

            if inside || has_popover || !visible || last_idle_draw.elapsed() >= Duration::from_millis(900) {
                if let Some(ref mut r) = renderer {
                    render_dock_frame(
                        hwnd,
                        r,
                        win_x,
                        win_y,
                        win_w,
                        win_h,
                        icon_base,
                        &cached_entries,
                        &cached_live,
                        &settings,
                        local_mx,
                        local_my,
                        inside,
                    );
                    last_idle_draw = Instant::now();
                }

                if !visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    visible = true;
                }
                SetWindowPos(hwnd, HWND_TOPMOST, win_x, win_y, win_w, win_h, SWP_NOACTIVATE).ok();
            }
            std::thread::sleep(Duration::from_millis(if inside || has_popover { 22 } else { 90 }));
        }

        restore_windows_taskbar();
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn render_dock_frame(
    hwnd: HWND,
    r: &mut DockRenderer,
    win_x: i32,
    win_y: i32,
    win_w: i32,
    win_h: i32,
    icon_base: f32,
    entries: &[DockEntry],
    live: &LiveWidgetsSnapshot,
    settings: &Settings,
    mx: f32,
    my: f32,
    cursor_in: bool,
) {
    if !r.ensure_surface(win_w, win_h) {
        return;
    }
    let resolved = settings.resolved_colors();
    let rim = wallpaper_refraction_accent(settings);
    let rt = &r.rt;
    rt.BeginDraw();
    rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));

    let mut hit_list: Vec<(D2D_RECT_F, DockHitAction)> = Vec::new();
    let pop_wid = DOCK_POPOVER.lock().unwrap().clone();
    let pop_h = if pop_wid.is_some() { 200.0 } else { 0.0 };

    if settings.dock_edge == DockEdge::Bottom {
        let pill_h = icon_base + 18.0;
        let pill_y = win_h as f32 - pill_h - 6.0;
        let pad_x = 14.0;
        let gap = 9.0;
        let show_wids = settings.dock_show_widgets && !settings.dock_only_apps_pill;
        let lw_n = if show_wids { settings.dock_left_widgets.len().min(3) } else { 0 };
        let rw_n = if show_wids { settings.dock_right_widgets.len().min(3) } else { 0 };
        let wid_w = 104.0;
        let apps_n = entries.len() + 1;
        let lw_span = if lw_n > 0 { lw_n as f32 * (wid_w + 6.0) + 12.0 } else { 0.0 };
        let rw_span = if rw_n > 0 { rw_n as f32 * (wid_w + 6.0) + 12.0 } else { 0.0 };
        let apps_span = apps_n as f32 * icon_base + (apps_n.saturating_sub(1)) as f32 * gap;
        let pill_w = (pad_x * 2.0 + lw_span + apps_span + rw_span).min(win_w as f32 - 8.0);
        let pill_x = ((win_w as f32) - pill_w) * 0.5;
        let dock_rect = D2D_RECT_F { left: pill_x, top: pill_y, right: pill_x + pill_w, bottom: pill_y + pill_h };

        draw_liquid_glass_panel(
            rt,
            dock_rect,
            21.0,
            resolved.bg,
            rim,
            resolved.border,
            settings.pill_opacity.clamp(0.70, 0.96),
            settings.glass_refraction,
        );

        let mut cursor_x = pill_x + pad_x;

        // 1. Left Live Widgets
        if show_wids {
            for wid in settings.dock_left_widgets.iter().take(3) {
                let (lbl, val) = live_widget_summary(wid, settings, live);
                let wrc = D2D_RECT_F { left: cursor_x, top: pill_y + 8.0, right: cursor_x + wid_w, bottom: pill_y + pill_h - 8.0 };
                let active = pop_wid.as_deref() == Some(wid.as_str());
                hit_list.push((wrc, DockHitAction::ToggleWidgetPopover(wid.clone())));
                draw_liquid_glass_panel(rt, wrc, 12.0, if active { resolved.accent } else { resolved.bg }, rim, if active { resolved.accent } else { resolved.border }, if active { 0.25 } else { 0.65 }, 0.85);
                if let (Ok(f_lbl), Ok(f_val), Ok(br_s), Ok(br_f)) = (
                    r.text_fmt(&settings.font_family, 9.2, false, 0),
                    r.text_fmt(&settings.font_family, 11.0, true, 0),
                    rt.CreateSolidColorBrush(&d2d(resolved.secondary, 0.95), None),
                    rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None),
                ) {
                    rt.DrawText(&OsStr::new(lbl).encode_wide().collect::<Vec<_>>(), &f_lbl, &D2D_RECT_F { left: wrc.left + 8.0, top: wrc.top + 3.0, right: wrc.right - 6.0, bottom: wrc.top + 16.0 }, &br_s, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    rt.DrawText(&OsStr::new(&val).encode_wide().collect::<Vec<_>>(), &f_val, &D2D_RECT_F { left: wrc.left + 8.0, top: wrc.top + 16.0, right: wrc.right - 6.0, bottom: wrc.bottom - 3.0 }, &br_f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                cursor_x += wid_w + 6.0;
            }
            if lw_n > 0 {
                if let Ok(div) = rt.CreateSolidColorBrush(&d2d(resolved.border, 0.6), None) {
                    rt.DrawLine(D2D_POINT_2F { x: cursor_x + 2.0, y: pill_y + 11.0 }, D2D_POINT_2F { x: cursor_x + 2.0, y: pill_y + pill_h - 11.0 }, &div, 1.0, None);
                }
                cursor_x += 12.0;
            }
        }

        // 2. Launchpad Grid Icon + Pinned / Running Apps
        let mut hovered_label: Option<(String, f32, usize)> = None;
        for slot_i in 0..apps_n {
            let cx = cursor_x + icon_base * 0.5;
            let dist = if cursor_in && my >= pill_y - 18.0 { (mx - cx).abs() } else { 999.0 };
            let boost = if dist < icon_base * 1.8 {
                let t = 1.0 - dist / (icon_base * 1.8);
                t * t * (settings.dock_magnification - 1.0)
            } else {
                0.0
            };
            let sz = icon_base * (1.0 + boost);
            let lift = boost * icon_base * 0.48;
            let tile = D2D_RECT_F { left: cx - sz * 0.5, top: pill_y + 7.0 - lift, right: cx + sz * 0.5, bottom: pill_y + 7.0 - lift + sz };

            if slot_i == 0 {
                hit_list.push((tile, DockHitAction::LaunchLaunchpad));
                draw_liquid_glass_panel(rt, tile, 12.0, resolved.accent, rim, resolved.accent, 0.34, 1.0);
                if let (Ok(fmt), Ok(fg_br)) = (r.text_fmt(&settings.font_family, sz * 0.32, true, 1), rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None)) {
                    rt.DrawText(&OsStr::new("APPS").encode_wide().collect::<Vec<_>>(), &fmt, &tile, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                if dist < icon_base * 0.52 && cursor_in {
                    hovered_label = Some(("Apps Launchpad (Grid)".to_string(), cx, 0));
                }
            } else {
                let ent = &entries[slot_i - 1];
                hit_list.push((tile, DockHitAction::ActivateApp { hwnd_isize: ent.hwnd_isize, target: ent.target.clone(), label: ent.label.clone() }));
                if dist < icon_base * 0.52 && cursor_in {
                    hovered_label = Some((ent.label.clone(), cx, slot_i));
                }
                if let Ok(tile_br) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: ent.color.r, g: ent.color.g, b: ent.color.b, a: 0.92 }, None) {
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: tile, radiusX: 11.0, radiusY: 11.0 }, &tile_br);
                }
                if let Ok(gloss_br) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.28 }, None) {
                    rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: tile, radiusX: 11.0, radiusY: 11.0 }, &gloss_br, 1.0, None);
                }
                if let (Ok(fmt), Ok(fg_br)) = (r.text_fmt(&settings.font_family, sz * 0.33, true, 1), rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.96, g: 0.98, b: 1.0, a: 1.0 }, None)) {
                    rt.DrawText(&OsStr::new(&ent.badge).encode_wide().collect::<Vec<_>>(), &fmt, &tile, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                if ent.running {
                    if let Ok(dot_br) = rt.CreateSolidColorBrush(&d2d(resolved.accent, 0.95), None) {
                        rt.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: dock_rect.bottom - 5.0 }, radiusX: 2.3, radiusY: 2.3 }, &dot_br);
                    }
                }
            }
            cursor_x += icon_base + gap;
        }

        // 3. Right Live Widgets
        if show_wids && rw_n > 0 {
            if let Ok(div) = rt.CreateSolidColorBrush(&d2d(resolved.border, 0.6), None) {
                rt.DrawLine(D2D_POINT_2F { x: cursor_x - 2.0, y: pill_y + 11.0 }, D2D_POINT_2F { x: cursor_x - 2.0, y: pill_y + pill_h - 11.0 }, &div, 1.0, None);
            }
            cursor_x += 6.0;
            for wid in settings.dock_right_widgets.iter().take(3) {
                let (lbl, val) = live_widget_summary(wid, settings, live);
                let wrc = D2D_RECT_F { left: cursor_x, top: pill_y + 8.0, right: cursor_x + wid_w, bottom: pill_y + pill_h - 8.0 };
                let active = pop_wid.as_deref() == Some(wid.as_str());
                hit_list.push((wrc, DockHitAction::ToggleWidgetPopover(wid.clone())));
                draw_liquid_glass_panel(rt, wrc, 12.0, if active { resolved.accent } else { resolved.bg }, rim, if active { resolved.accent } else { resolved.border }, if active { 0.25 } else { 0.65 }, 0.85);
                if let (Ok(f_lbl), Ok(f_val), Ok(br_s), Ok(br_f)) = (
                    r.text_fmt(&settings.font_family, 9.2, false, 0),
                    r.text_fmt(&settings.font_family, 11.0, true, 0),
                    rt.CreateSolidColorBrush(&d2d(resolved.secondary, 0.95), None),
                    rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None),
                ) {
                    rt.DrawText(&OsStr::new(lbl).encode_wide().collect::<Vec<_>>(), &f_lbl, &D2D_RECT_F { left: wrc.left + 8.0, top: wrc.top + 3.0, right: wrc.right - 6.0, bottom: wrc.top + 16.0 }, &br_s, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    rt.DrawText(&OsStr::new(&val).encode_wide().collect::<Vec<_>>(), &f_val, &D2D_RECT_F { left: wrc.left + 8.0, top: wrc.top + 16.0, right: wrc.right - 6.0, bottom: wrc.bottom - 3.0 }, &br_f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
                cursor_x += wid_w + 6.0;
            }
        }

        // Optional Two-Tier Liquid Glass Module Telemetry Deck (Clock + CPU/RAM Segment Bars + Battery Ring)
        if settings.dock_module_style && pop_wid.is_none() {
            let deck_w = pill_w.clamp(380.0, 520.0);
            let deck_x = (win_w as f32 - deck_w) * 0.5;
            let deck_rc = D2D_RECT_F { left: deck_x, top: (pill_y - 31.0).max(4.0), right: deck_x + deck_w, bottom: pill_y - 5.0 };
            draw_liquid_glass_panel(rt, deck_rc, 12.0, resolved.bg, rim, resolved.border, 0.88, settings.glass_refraction);
            let st_snap = GLOBAL_STATE.lock().unwrap().clone();
            let lt = crate::renderer::local_system_time_pub();
            let clk = format!("{} · {} {:02} {}", crate::renderer::format_clock(&lt, settings), crate::renderer::short_weekday(lt.wDayOfWeek), lt.wDay, crate::renderer::short_month(lt.wMonth));
            if let (Ok(f_clk), Ok(fg_br), Ok(sec_br)) = (
                r.text_fmt(&settings.font_family, 10.2, true, 0),
                rt.CreateSolidColorBrush(&d2d(resolved.fg, 0.96), None),
                rt.CreateSolidColorBrush(&d2d(resolved.secondary, 0.90), None),
            ) {
                rt.DrawText(&OsStr::new(&clk).encode_wide().collect::<Vec<_>>(), &f_clk, &D2D_RECT_F { left: deck_rc.left + 12.0, top: deck_rc.top, right: deck_rc.left + 165.0, bottom: deck_rc.bottom }, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                let cpu_x0 = deck_rc.left + 170.0;
                rt.DrawText(&OsStr::new("CPU").encode_wide().collect::<Vec<_>>(), &f_clk, &D2D_RECT_F { left: cpu_x0, top: deck_rc.top, right: cpu_x0 + 28.0, bottom: deck_rc.bottom }, &sec_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                let active_cpu = ((st_snap.hardware.cpu_percent / 10.0).round() as usize).clamp(1, 10);
                let active_ram = ((st_snap.hardware.ram_percent / 10.0).round() as usize).clamp(1, 10);
                if let (Ok(on_br), Ok(off_br)) = (
                    rt.CreateSolidColorBrush(&d2d(resolved.accent, 0.92), None),
                    rt.CreateSolidColorBrush(&d2d(resolved.border, 0.35), None),
                ) {
                    for s_i in 0..10usize {
                        let sx = cpu_x0 + 30.0 + (s_i as f32) * 5.0;
                        let seg_c = D2D_RECT_F { left: sx, top: deck_rc.top + 8.0, right: sx + 3.4, bottom: deck_rc.bottom - 8.0 };
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: seg_c, radiusX: 1.5, radiusY: 1.5 }, if s_i < active_cpu { &on_br } else { &off_br });
                    }
                    let ram_x0 = cpu_x0 + 88.0;
                    rt.DrawText(&OsStr::new("RAM").encode_wide().collect::<Vec<_>>(), &f_clk, &D2D_RECT_F { left: ram_x0, top: deck_rc.top, right: ram_x0 + 30.0, bottom: deck_rc.bottom }, &sec_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    for s_i in 0..10usize {
                        let sx = ram_x0 + 32.0 + (s_i as f32) * 5.0;
                        let seg_r = D2D_RECT_F { left: sx, top: deck_rc.top + 8.0, right: sx + 3.4, bottom: deck_rc.bottom - 8.0 };
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: seg_r, radiusX: 1.5, radiusY: 1.5 }, if s_i < active_ram { &on_br } else { &off_br });
                    }
                }
            }
            crate::renderer::draw_battery_ring_on_rt(rt, deck_rc.right - 22.0, (deck_rc.top + deck_rc.bottom) * 0.5, 7.5, st_snap.battery.percent, st_snap.battery.charging, 1.0);
        }

        // Hover Tooltip + Open Window Preview subtitle
        if let Some((lbl, cx, slot_i)) = hovered_label {
            if pop_wid.is_none() {
                let win_hint = if slot_i > 0 {
                    let count = entries[slot_i - 1].open_windows.len();
                    if count > 1 { format!("{lbl} ({count} windows)") } else { lbl }
                } else {
                    lbl
                };
                let tw = ((win_hint.len() as f32) * 7.5 + 26.0).max(88.0);
                let tip_y = if settings.dock_module_style { pill_y - 62.0 } else { pill_y - 34.0 };
                let tip_rc = D2D_RECT_F { left: (cx - tw * 0.5).max(4.0), top: tip_y.max(4.0), right: (cx + tw * 0.5).min(win_w as f32 - 4.0), bottom: (tip_y + 26.0).max(30.0) };
                draw_liquid_glass_panel(rt, tip_rc, 10.0, resolved.bg, rim, resolved.accent, 0.94, 1.0);
                if let (Ok(fmt), Ok(fg_br)) = (r.text_fmt(&settings.font_family, 11.2, false, 1), rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None)) {
                    rt.DrawText(&OsStr::new(&win_hint).encode_wide().collect::<Vec<_>>(), &fmt, &tip_rc, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
        }

        // Interactive Liquid Glass Widget Popover above Dock!
        if let Some(ref wid) = pop_wid {
            let pw = 340.0f32.min(win_w as f32 - 20.0);
            let px = (win_w as f32 - pw) * 0.5;
            let prc = D2D_RECT_F { left: px, top: 8.0, right: px + pw, bottom: 8.0 + pop_h - 14.0 };
            draw_dock_widget_popover(r, wid, prc, settings, live, &resolved, rim, &mut hit_list);
        }
    } else {
        // Left or Right vertical edge dock
        let pill_w = icon_base + 18.0;
        let pill_x = if settings.dock_edge == DockEdge::Left { 6.0 } else { win_w as f32 - pill_w - 6.0 };
        let dock_rect = D2D_RECT_F { left: pill_x, top: 10.0, right: pill_x + pill_w, bottom: win_h as f32 - 10.0 };
        draw_liquid_glass_panel(rt, dock_rect, 20.0, resolved.bg, rim, resolved.border, 0.92, settings.glass_refraction);
        for (i, ent) in entries.iter().take(9).enumerate() {
            let y = 20.0 + (i as f32) * (icon_base + 8.0);
            let tile = D2D_RECT_F { left: pill_x + 9.0, top: y, right: pill_x + 9.0 + icon_base, bottom: y + icon_base };
            hit_list.push((tile, DockHitAction::ActivateApp { hwnd_isize: ent.hwnd_isize, target: ent.target.clone(), label: ent.label.clone() }));
            if let Ok(tile_br) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: ent.color.r, g: ent.color.g, b: ent.color.b, a: 0.92 }, None) {
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: tile, radiusX: 11.0, radiusY: 11.0 }, &tile_br);
            }
            if let (Ok(fmt), Ok(fg_br)) = (r.text_fmt(&settings.font_family, icon_base * 0.34, true, 1), rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.96, g: 0.98, b: 1.0, a: 1.0 }, None)) {
                rt.DrawText(&OsStr::new(&ent.badge).encode_wide().collect::<Vec<_>>(), &fmt, &tile, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
        }
    }

    *DOCK_HITS.lock().unwrap() = hit_list;
    let _ = rt.EndDraw(None, None);

    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let _ = UpdateLayeredWindow(
        hwnd,
        None,
        Some(&POINT { x: win_x, y: win_y }),
        Some(&SIZE { cx: win_w, cy: win_h }),
        r.mem_dc,
        Some(&POINT { x: 0, y: 0 }),
        windows::Win32::Foundation::COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
}

unsafe fn draw_dock_widget_popover(
    r: &DockRenderer,
    wid: &str,
    rc: D2D_RECT_F,
    settings: &Settings,
    live: &LiveWidgetsSnapshot,
    resolved: &ResolvedThemeColors,
    rim: RgbaColor,
    hits: &mut Vec<(D2D_RECT_F, DockHitAction)>,
) {
    let rt = &r.rt;
    draw_liquid_glass_panel(rt, rc, 18.0, resolved.bg, rim, resolved.accent, 0.96, settings.glass_refraction);
    let def_name = widgets::find_widget(wid).map(|w| w.name).unwrap_or("Live Widget");
    let def_desc = widgets::find_widget(wid).map(|w| w.summary).unwrap_or("");

    let draw_l = |txt: &str, b: D2D_RECT_F, sz: f32, bold: bool, col: RgbaColor| {
        if let (Ok(fmt), Ok(br)) = (r.text_fmt(&settings.font_family, sz, bold, 0), rt.CreateSolidColorBrush(&d2d(col, 1.0), None)) {
            rt.DrawText(&OsStr::new(txt).encode_wide().collect::<Vec<_>>(), &fmt, &b, &br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    };
    let draw_btn = |txt: &str, b: D2D_RECT_F, cmd: &str, primary: bool, hits: &mut Vec<(D2D_RECT_F, DockHitAction)>| {
        hits.push((b, DockHitAction::PopoverCmd(cmd.to_string())));
        draw_liquid_glass_panel(rt, b, 9.0, if primary { resolved.accent } else { resolved.bg }, rim, resolved.border, if primary { 0.30 } else { 0.80 }, 0.9);
        if let (Ok(fmt), Ok(br)) = (r.text_fmt(&settings.font_family, 11.0, true, 1), rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None)) {
            rt.DrawText(&OsStr::new(txt).encode_wide().collect::<Vec<_>>(), &fmt, &b, &br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    };

    draw_l(def_name, D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 10.0, right: rc.right - 44.0, bottom: rc.top + 30.0 }, 13.5, true, resolved.fg);
    let cls_rc = D2D_RECT_F { left: rc.right - 36.0, top: rc.top + 10.0, right: rc.right - 12.0, bottom: rc.top + 32.0 };
    hits.push((cls_rc, DockHitAction::ClosePopover));
    draw_liquid_glass_panel(rt, cls_rc, 8.0, resolved.bg, rim, resolved.border, 0.8, 0.8);
    if let (Ok(fmt), Ok(br)) = (r.text_fmt(&settings.font_family, 11.0, true, 1), rt.CreateSolidColorBrush(&d2d(resolved.fg, 1.0), None)) {
        rt.DrawText(&OsStr::new("X").encode_wide().collect::<Vec<_>>(), &fmt, &cls_rc, &br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
    }

    match wid {
        "pomodoro" => {
            let secs = {
                let st = GLOBAL_STATE.lock().unwrap();
                if st.timer.running { st.timer.remaining_sec.ceil() as u64 } else { settings.pomodoro_work_mins as u64 * 60 }
            };
            draw_l(&format!("{:02}:{:02}  -  Focus Session", secs / 60, secs % 60), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 42.0, right: rc.right - 14.0, bottom: rc.top + 74.0 }, 18.0, true, resolved.accent);
            draw_btn("Start / Pause", D2D_RECT_F { left: rc.left + 14.0, top: rc.bottom - 48.0, right: rc.left + 148.0, bottom: rc.bottom - 14.0 }, "pomodoro_toggle", true, hits);
            draw_btn("Reset 25m", D2D_RECT_F { left: rc.left + 158.0, top: rc.bottom - 48.0, right: rc.right - 14.0, bottom: rc.bottom - 14.0 }, "pomodoro_reset", false, hits);
        }
        "weather" | "today-forecast" | "clock-weather" => {
            draw_l(&format!("{:.0}°C {}  ({}  H:{:.0}° / L:{:.0}°)", live.weather_temp_c, live.weather_cond, live.weather_city, live.weather_high_c, live.weather_low_c), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 38.0, right: rc.right - 14.0, bottom: rc.top + 62.0 }, 13.0, true, resolved.accent);
            let forecast = if live.weather_7day.is_empty() { "Open-Meteo 7-day sync ready".to_string() } else { live.weather_7day.iter().take(4).cloned().collect::<Vec<_>>().join("  |  ") };
            draw_l(&forecast, D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 68.0, right: rc.right - 14.0, bottom: rc.top + 96.0 }, 11.0, false, resolved.secondary);
            draw_l(&format!("Humidity: {}%  |  Wind: {:.0} km/h  |  Sun {} - {}", live.weather_humidity, live.weather_wind_kmh, live.weather_sunrise, live.weather_sunset), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 100.0, right: rc.right - 14.0, bottom: rc.top + 124.0 }, 10.5, false, resolved.fg);
        }
        "ai-limits" | "claude-usage" | "chatgpt-usage" => {
            draw_l(&format!("Claude Code (5h): {} active session(s), last {}m ago", live.claude_sessions, live.claude_recent_mins), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 44.0, right: rc.right - 14.0, bottom: rc.top + 70.0 }, 11.5, true, resolved.fg);
            draw_l(&format!("ChatGPT Codex (5h): {} active session(s), last {}m ago", live.codex_sessions, live.codex_recent_mins), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 76.0, right: rc.right - 14.0, bottom: rc.top + 102.0 }, 11.5, true, resolved.accent);
            draw_l("Read directly from local ~/.claude & ~/.codex logs.", D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 114.0, right: rc.right - 14.0, bottom: rc.top + 136.0 }, 10.5, false, resolved.secondary);
        }
        "window-layouts" => {
            let ud = storage::load_user_data();
            let count = ud.window_layouts.len();
            draw_l(&format!("{count} saved layout(s). Restore open apps cleanly."), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 38.0, right: rc.right - 14.0, bottom: rc.top + 60.0 }, 11.5, false, resolved.secondary);
            draw_btn("Save Current Layout", D2D_RECT_F { left: rc.left + 14.0, top: rc.bottom - 48.0, right: rc.left + 168.0, bottom: rc.bottom - 14.0 }, "layout_save", true, hits);
            if let Some(first) = ud.window_layouts.first() {
                draw_btn(&format!("Restore '{}'", first.name), D2D_RECT_F { left: rc.left + 178.0, top: rc.bottom - 48.0, right: rc.right - 14.0, bottom: rc.bottom - 14.0 }, "layout_restore_first", false, hits);
            }
        }
        "wallpaper" => {
            draw_l(&format!("Active Backdrop: {}", settings.active_wallpaper_id), D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 42.0, right: rc.right - 14.0, bottom: rc.top + 70.0 }, 12.0, true, resolved.accent);
            draw_btn("Shuffle 4K Wallpaper", D2D_RECT_F { left: rc.left + 14.0, top: rc.bottom - 48.0, right: rc.left + 188.0, bottom: rc.bottom - 14.0 }, "shuffle_wallpaper", true, hits);
            draw_btn("Open Studio Gallery", D2D_RECT_F { left: rc.left + 196.0, top: rc.bottom - 48.0, right: rc.right - 14.0, bottom: rc.bottom - 14.0 }, "open_studio", false, hits);
        }
        _ => {
            let (_, val) = live_widget_summary(wid, settings, live);
            draw_l(&val, D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 40.0, right: rc.right - 14.0, bottom: rc.top + 74.0 }, 16.0, true, resolved.accent);
            draw_l(def_desc, D2D_RECT_F { left: rc.left + 14.0, top: rc.top + 78.0, right: rc.right - 14.0, bottom: rc.top + 118.0 }, 11.0, false, resolved.secondary);
            draw_btn("Configure in Studio", D2D_RECT_F { left: rc.left + 14.0, top: rc.bottom - 48.0, right: rc.right - 14.0, bottom: rc.bottom - 14.0 }, "open_studio", false, hits);
        }
    }
}

fn activate_dock_entry(hwnd_isize: isize, target: &str, label: &str) {
    if hwnd_isize != 0 {
        unsafe {
            let target_w = HWND(hwnd_isize as *mut std::ffi::c_void);
            if IsIconic(target_w).as_bool() {
                let _ = ShowWindow(target_w, SW_RESTORE);
            }
            let _ = SetForegroundWindow(target_w);
        }
    } else if !target.is_empty() {
        let now_unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        storage::record_recent_launch(label, target, "Dock", now_unix);
        let wide: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
        unsafe {
            let _ = ShellExecuteW(None, None, PCWSTR(wide.as_ptr()), None, None, SW_SHOW);
        }
    }
}

unsafe extern "system" fn dock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            if let Ok(h) = LoadCursorW(None, IDC_HAND) {
                SetCursor(h);
            }
            LRESULT(1)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut std::ffi::c_void);
            let mut buf = [0u16; 520];
            if DragQueryFileW(hdrop, 0, Some(&mut buf)) > 0 {
                let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let path_s = String::from_utf16_lossy(&buf[..nul]);
                let p = Path::new(&path_s);
                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("App").to_string();
                let mut s = storage::load_settings();
                if !s.dock_pinned_apps.iter().any(|a| a.target.eq_ignore_ascii_case(&path_s)) {
                    s.dock_pinned_apps.push(DockPinnedApp {
                        id: name.to_ascii_lowercase().replace(' ', "-"),
                        name,
                        target: path_s,
                    });
                    let _ = storage::save_settings(&s);
                }
            }
            DragFinish(hdrop);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let mx = (lparam.0 & 0xFFFF) as i16 as f32;
            let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let clicked = DOCK_HITS
                .lock()
                .unwrap()
                .iter()
                .find(|(rc, _)| mx >= rc.left && mx <= rc.right && my >= rc.top && my <= rc.bottom)
                .map(|(_, a)| a.clone());
            if let Some(act) = clicked {
                match act {
                    DockHitAction::LaunchLaunchpad => crate::launchpad::toggle(),
                    DockHitAction::ActivateApp { hwnd_isize, target, label } => {
                        *DOCK_POPOVER.lock().unwrap() = None;
                        activate_dock_entry(hwnd_isize, &target, &label);
                    }
                    DockHitAction::ToggleWidgetPopover(wid) => {
                        let mut g = DOCK_POPOVER.lock().unwrap();
                        if g.as_deref() == Some(wid.as_str()) {
                            *g = None;
                        } else {
                            *g = Some(wid);
                        }
                    }
                    DockHitAction::ClosePopover => *DOCK_POPOVER.lock().unwrap() = None,
                    DockHitAction::PopoverCmd(cmd) => match cmd.as_str() {
                        "pomodoro_toggle" => {
                            let is_running = GLOBAL_STATE.lock().unwrap().timer.running;
                            if is_running {
                                crate::state::toggle_timer_pause();
                            } else {
                                let mins = storage::load_settings().pomodoro_work_mins.max(1);
                                crate::state::start_timer(mins * 60, "Focus Pomodoro");
                            }
                        }
                        "pomodoro_reset" => {
                            crate::state::stop_timer();
                        }
                        "layout_save" => {
                            desktop_tools::capture_current_window_layout("Workspace");
                            desktop_tools::push_lumora_toast("Window Layout Saved", "Current monitor layout captured.");
                        }
                        "layout_restore_first" => {
                            if let Some(first) = storage::load_user_data().window_layouts.first() {
                                desktop_tools::restore_window_layout(first);
                            }
                        }
                        "shuffle_wallpaper" => {
                            let paths = wallpapers::ensure_bundled_wallpapers();
                            if !paths.is_empty() {
                                let cur = storage::load_settings().active_wallpaper_id;
                                let idx = wallpapers::WALLPAPERS
                                    .iter()
                                    .position(|w| w.id == cur)
                                    .map(|i| (i + 1) % wallpapers::WALLPAPERS.len())
                                    .unwrap_or(0);
                                if let Some(p) = paths.get(idx) {
                                    wallpapers::apply_desktop_wallpaper(p);
                                }
                                let mut s = storage::load_settings();
                                if let Some(w) = wallpapers::WALLPAPERS.get(idx) {
                                    s.active_wallpaper_id = w.id.to_string();
                                }
                                let _ = storage::save_settings(&s);
                            }
                        }
                        "open_studio" => {
                            *DOCK_POPOVER.lock().unwrap() = None;
                            launch_control_center();
                        }
                        _ => {}
                    },
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_dock_context_menu(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE | WM_TIMER => LRESULT(0),
        WM_DESTROY => {
            restore_windows_taskbar();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_dock_context_menu(hwnd: HWND) {
    let Ok(hmenu) = CreatePopupMenu() else {
        return;
    };
    let s = storage::load_settings();
    let items: &[(usize, &str, bool)] = &[
        (9001, "Open Lumora Studio", false),
        (9010, "Open Apps Launchpad", false),
        (0, "", false),
        (9011, "Only-Apps Mini Pill", s.dock_only_apps_pill),
        (9015, "Two-Tier Module Deck", s.dock_module_style),
        (9012, "Edge: Bottom", s.dock_edge == DockEdge::Bottom),
        (9013, "Edge: Left", s.dock_edge == DockEdge::Left),
        (9014, "Edge: Right", s.dock_edge == DockEdge::Right),
        (0, "", false),
        (9020, "Profile: Focus", s.active_profile == "focus"),
        (9021, "Profile: Build & Dev", s.active_profile == "build"),
        (9022, "Profile: Founders & Track", s.active_profile == "track"),
        (9023, "Profile: Creators & Stream", s.active_profile == "creators"),
        (9024, "Profile: Gamers", s.active_profile == "gamers"),
        (9025, "Profile: Students & Minimal", s.active_profile == "students"),
        (0, "", false),
        (9006, "Save Window Layout", false),
        (9007, "Tile Top Windows Grid", false),
        (9002, "Task Manager", false),
        (0, "", false),
        (9004, "Show Windows Taskbar", false),
        (9005, "Turn Off Glass Dock", false),
    ];
    for &(id, lbl, checked) in items {
        if id == 0 {
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        } else {
            let w: Vec<u16> = OsStr::new(lbl).encode_wide().chain(Some(0)).collect();
            let flags = MF_STRING | if checked { MF_CHECKED } else { Default::default() };
            let _ = AppendMenuW(hmenu, flags, id, PCWSTR(w.as_ptr()));
        }
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(hmenu, TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, None);
    let _ = DestroyMenu(hmenu);

    let mut next_s = storage::load_settings();
    let mut save = false;
    match cmd.0 {
        9001 => launch_control_center(),
        9010 => crate::launchpad::toggle(),
        9011 => { next_s.dock_only_apps_pill = !next_s.dock_only_apps_pill; save = true; }
        9015 => { next_s.dock_module_style = !next_s.dock_module_style; save = true; }
        9012 => { next_s.dock_edge = DockEdge::Bottom; save = true; }
        9013 => { next_s.dock_edge = DockEdge::Left; save = true; }
        9014 => { next_s.dock_edge = DockEdge::Right; save = true; }
        9020..=9025 => {
            let ids = ["focus", "build", "track", "creators", "gamers", "students"];
            if let Some(pid) = ids.get((cmd.0 - 9020) as usize) {
                if let Some(prof) = widgets::find_profile(pid) {
                    next_s.active_profile = prof.id.to_string();
                    next_s.apply_theme_preset(prof.material_id);
                    next_s.dock_left_widgets = prof.dock_left_widgets.iter().map(|s| s.to_string()).collect();
                    next_s.dock_right_widgets = prof.dock_right_widgets.iter().map(|s| s.to_string()).collect();
                    save = true;
                }
            }
        }
        9006 => { desktop_tools::capture_current_window_layout("Quick Snapshot"); }
        9007 => desktop_tools::tile_foreground_window(TileCommand::ArrangeGrid),
        9002 => {
            let w: Vec<u16> = OsStr::new("taskmgr.exe").encode_wide().chain(Some(0)).collect();
            let _ = ShellExecuteW(None, None, PCWSTR(w.as_ptr()), None, None, SW_SHOW);
        }
        9004 => {
            next_s.dock_replace_taskbar = false;
            save = true;
            restore_windows_taskbar();
        }
        9005 => {
            next_s.dock_enabled = false;
            next_s.dock_replace_taskbar = false;
            save = true;
            restore_windows_taskbar();
        }
        _ => {}
    }
    if save {
        let _ = storage::save_settings(&next_s);
    }
}
