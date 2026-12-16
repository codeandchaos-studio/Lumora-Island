use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lumora_core::{RgbaColor, Settings, storage};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1DCRenderTarget,
    ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    EnumWindows, FindWindowW, GetCursorPos, GetWindowTextW, GetWindowThreadProcessId,
    HWND_TOPMOST, IDC_HAND, IsIconic, IsWindowVisible, LoadCursorW, MF_SEPARATOR, MF_STRING, MSG,
    PM_REMOVE, PeekMessageW, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE,
    SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu,
    TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::tray::launch_control_center;
use crate::watchers::should_stop;

static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
struct DockEntry {
    label: String,
    badge: String,
    target: String,
    hwnd_isize: isize,
    running: bool,
    color: RgbaColor,
}

static DOCK_STATE: Mutex<Vec<(D2D_RECT_F, DockEntry)>> = Mutex::new(Vec::new());
static DOCK_CURSOR: Mutex<(f32, f32, bool)> = Mutex::new((-1000.0, -1000.0, false));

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
    _factory: ID2D1Factory,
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
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let dc_target = factory.CreateDCRenderTarget(&props)?;
            let rt: ID2D1RenderTarget = dc_target.cast()?;
            let mem_dc = CreateCompatibleDC(HDC::default());
            Ok(Self {
                _factory: factory,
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

    fn text_fmt(&self, family: &str, size: f32, bold: bool) -> windows::core::Result<IDWriteTextFormat> {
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
            let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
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
        0 => RgbaColor::new(0.08, 0.38, 0.88, 1.0), // Lumora sapphire
        1 => RgbaColor::new(0.18, 0.82, 0.96, 1.0), // Cyan ice
        2 => RgbaColor::new(0.32, 0.54, 0.96, 1.0), // Glacial indigo
        3 => RgbaColor::new(0.14, 0.72, 0.56, 1.0), // Emerald
        _ => RgbaColor::new(0.45, 0.40, 0.92, 1.0), // Cobalt violet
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
        });
    }

    // Add active visible windows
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

    for (h_isize, title) in wins.into_iter().take(6) {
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
            });
        }
    }

    entries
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
            88,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        SetTimer(hwnd, 77, 40, None);
        let mut renderer = DockRenderer::new().ok();
        let mut visible = false;
        let mut tick = 0u64;
        let mut cached_entries: Vec<DockEntry> = Vec::new();
        let mut msg = MSG::default();

        while !should_stop() {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let settings = storage::load_settings();
            if !settings.dock_enabled {
                set_windows_taskbar_hidden(false);
                if visible {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                }
                std::thread::sleep(Duration::from_millis(240));
                continue;
            }

            set_windows_taskbar_hidden(settings.dock_replace_taskbar);
            if tick % 18 == 0 {
                cached_entries = collect_dock_entries(&settings);
            }
            tick = tick.wrapping_add(1);

            let sw = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CXSCREEN);
            let sh = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(SM_CYSCREEN);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let near_bottom = pt.y >= sh - 86;
            if settings.dock_auto_hide && !near_bottom {
                if visible {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                }
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }

            let icon_base = settings.dock_size.clamp(36.0, 62.0);
            let count = cached_entries.len().max(1) as f32;
            let gap = 10.0;
            let dock_inner_w = count * icon_base + (count - 1.0) * gap + 28.0;
            let win_w = (dock_inner_w + 80.0).ceil() as i32;
            let win_h = (icon_base * 1.9 + 46.0).ceil() as i32;
            let win_x = (sw - win_w) / 2;
            let bottom_margin = if settings.dock_replace_taskbar { 10 } else { 54 };
            let win_y = sh - win_h - bottom_margin;

            let local_mx = (pt.x - win_x) as f32;
            let local_my = (pt.y - win_y) as f32;
            let inside = local_mx >= 0.0 && local_mx <= win_w as f32 && local_my >= 0.0 && local_my <= win_h as f32;
            *DOCK_CURSOR.lock().unwrap() = (local_mx, local_my, inside);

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
                    &settings,
                    local_mx,
                    inside,
                );
            }

            if !visible {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                visible = true;
            }
            SetWindowPos(hwnd, HWND_TOPMOST, win_x, win_y, win_w, win_h, SWP_NOACTIVATE).ok();

            std::thread::sleep(Duration::from_millis(24));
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
    settings: &Settings,
    mx: f32,
    cursor_in: bool,
) {
    if !r.ensure_surface(win_w, win_h) {
        return;
    }
    let resolved = settings.resolved_colors();
    let rt = &r.rt;
    rt.BeginDraw();
    rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));

    let pill_h = icon_base + 18.0;
    let pill_y = win_h as f32 - pill_h - 6.0;
    let pad_x = 14.0;
    let gap = 10.0;
    let count = entries.len().max(1);
    let content_w = (count as f32) * icon_base + ((count - 1) as f32) * gap;
    let pill_w = content_w + pad_x * 2.0;
    let pill_x = ((win_w as f32) - pill_w) * 0.5;

    let dock_rect = D2D_RECT_F {
        left: pill_x,
        top: pill_y,
        right: pill_x + pill_w,
        bottom: pill_y + pill_h,
    };

    if let Ok(bg_br) = rt.CreateSolidColorBrush(
        &D2D1_COLOR_F {
            r: resolved.bg.r,
            g: resolved.bg.g,
            b: resolved.bg.b,
            a: 0.88,
        },
        None,
    ) {
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: dock_rect, radiusX: 20.0, radiusY: 20.0 },
            &bg_br,
        );
    }

    // Specular Apple glass top rim + sapphire logo edge highlight
    if let Ok(rim_br) = rt.CreateSolidColorBrush(
        &D2D1_COLOR_F {
            r: resolved.accent.r,
            g: resolved.accent.g,
            b: resolved.accent.b,
            a: 0.34,
        },
        None,
    ) {
        rt.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: dock_rect, radiusX: 20.0, radiusY: 20.0 },
            &rim_br,
            1.1,
            None,
        );
    }

    let mut hit_list = Vec::new();
    let mut hovered_label: Option<(String, f32)> = None;

    let start_x = pill_x + pad_x;
    for (i, ent) in entries.iter().enumerate() {
        let cx = start_x + (i as f32) * (icon_base + gap) + icon_base * 0.5;
        let dist = if cursor_in { (mx - cx).abs() } else { 999.0 };
        let boost = if dist < icon_base * 1.9 {
            let t = 1.0 - dist / (icon_base * 1.9);
            t * t * (settings.dock_magnification - 1.0)
        } else {
            0.0
        };
        let sz = icon_base * (1.0 + boost);
        let lift = boost * icon_base * 0.55;
        let left = cx - sz * 0.5;
        let top = pill_y + 7.0 - lift;
        let tile = D2D_RECT_F {
            left,
            top,
            right: left + sz,
            bottom: top + sz,
        };
        hit_list.push((tile, ent.clone()));

        if dist < icon_base * 0.55 && cursor_in {
            hovered_label = Some((ent.label.clone(), cx));
        }

        if let Ok(tile_br) = rt.CreateSolidColorBrush(
            &D2D1_COLOR_F { r: ent.color.r, g: ent.color.g, b: ent.color.b, a: 0.92 },
            None,
        ) {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: tile, radiusX: 11.0, radiusY: 11.0 },
                &tile_br,
            );
        }
        if let Ok(gloss_br) = rt.CreateSolidColorBrush(
            &D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.25 },
            None,
        ) {
            rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: tile, radiusX: 11.0, radiusY: 11.0 },
                &gloss_br,
                1.0,
                None,
            );
        }
        if let (Ok(fmt), Ok(fg_br)) = (
            r.text_fmt(&settings.font_family, sz * 0.34, true),
            rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.96, g: 0.98, b: 1.0, a: 1.0 }, None),
        ) {
            let wide: Vec<u16> = OsStr::new(&ent.badge).encode_wide().collect();
            rt.DrawText(&wide, &fmt, &tile, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }

        if ent.running {
            if let Ok(dot_br) = rt.CreateSolidColorBrush(
                &D2D1_COLOR_F { r: resolved.accent.r, g: resolved.accent.g, b: resolved.accent.b, a: 0.95 },
                None,
            ) {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: dock_rect.bottom - 5.0 },
                        radiusX: 2.3,
                        radiusY: 2.3,
                    },
                    &dot_br,
                );
            }
        }
    }

    if let Some((lbl, cx)) = hovered_label {
        let tw = ((lbl.len() as f32) * 7.6 + 24.0).max(74.0);
        let tip_rc = D2D_RECT_F {
            left: (cx - tw * 0.5).max(4.0),
            top: 4.0,
            right: (cx + tw * 0.5).min(win_w as f32 - 4.0),
            bottom: 28.0,
        };
        if let (Ok(bg_br), Ok(rim_br), Ok(fmt), Ok(fg_br)) = (
            rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.03, g: 0.06, b: 0.14, a: 0.92 }, None),
            rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: resolved.accent.r, g: resolved.accent.g, b: resolved.accent.b, a: 0.4 }, None),
            r.text_fmt(&settings.font_family, 11.2, false),
            rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.95, g: 0.97, b: 1.0, a: 1.0 }, None),
        ) {
            rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: tip_rc, radiusX: 9.0, radiusY: 9.0 },
                &bg_br,
            );
            rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: tip_rc, radiusX: 9.0, radiusY: 9.0 },
                &rim_br,
                1.0,
                None,
            );
            let wide: Vec<u16> = OsStr::new(&lbl).encode_wide().collect();
            rt.DrawText(&wide, &fmt, &tip_rc, &fg_br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    *DOCK_STATE.lock().unwrap() = hit_list;

    let _ = rt.EndDraw(None, None);

    let dst = POINT { x: win_x, y: win_y };
    let sz = SIZE { cx: win_w, cy: win_h };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        None,
        Some(&dst),
        Some(&sz),
        r.mem_dc,
        Some(&src),
        windows::Win32::Foundation::COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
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
        WM_MOUSEMOVE => LRESULT(0),
        WM_LBUTTONUP => {
            let mx = (lparam.0 & 0xFFFF) as i16 as f32;
            let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let clicked = {
                let guard = DOCK_STATE.lock().unwrap();
                guard
                    .iter()
                    .find(|(rc, _)| mx >= rc.left && mx <= rc.right && my >= rc.top && my <= rc.bottom)
                    .map(|(_, e)| e.clone())
            };
            if let Some(ent) = clicked {
                if ent.hwnd_isize != 0 {
                    let target_w = HWND(ent.hwnd_isize as *mut std::ffi::c_void);
                    if IsIconic(target_w).as_bool() {
                        let _ = ShowWindow(target_w, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(target_w);
                } else if !ent.target.is_empty() {
                    let now_unix = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    storage::record_recent_launch(&ent.label, &ent.target, "Dock", now_unix);
                    let wide: Vec<u16> = OsStr::new(&ent.target).encode_wide().chain(Some(0)).collect();
                    let _ = ShellExecuteW(None, None, PCWSTR(wide.as_ptr()), None, None, SW_SHOW);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_dock_context_menu(hwnd);
            LRESULT(0)
        }
        WM_TIMER => LRESULT(0),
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
    let items: &[(usize, &str)] = &[
        (9001, "Open Control Center"),
        (9002, "Task Manager"),
        (9003, "Display Settings"),
        (0, ""),
        (9004, "Restore Windows Taskbar"),
        (9005, "Turn Off Glass Dock"),
    ];
    for &(id, lbl) in items {
        if id == 0 {
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        } else {
            let w: Vec<u16> = OsStr::new(lbl).encode_wide().chain(Some(0)).collect();
            let _ = AppendMenuW(hmenu, MF_STRING, id, PCWSTR(w.as_ptr()));
        }
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        hmenu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = DestroyMenu(hmenu);

    match cmd.0 {
        9001 => launch_control_center(),
        9002 => {
            let w: Vec<u16> = OsStr::new("taskmgr.exe").encode_wide().chain(Some(0)).collect();
            let _ = ShellExecuteW(None, None, PCWSTR(w.as_ptr()), None, None, SW_SHOW);
        }
        9003 => {
            let w: Vec<u16> = OsStr::new("ms-settings:display").encode_wide().chain(Some(0)).collect();
            let _ = ShellExecuteW(None, None, PCWSTR(w.as_ptr()), None, None, SW_SHOW);
        }
        9004 => {
            let mut s = storage::load_settings();
            s.dock_replace_taskbar = false;
            let _ = storage::save_settings(&s);
            restore_windows_taskbar();
        }
        9005 => {
            let mut s = storage::load_settings();
            s.dock_enabled = false;
            s.dock_replace_taskbar = false;
            let _ = storage::save_settings(&s);
            restore_windows_taskbar();
        }
        _ => {}
    }
}
