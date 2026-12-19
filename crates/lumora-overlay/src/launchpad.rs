//! Fullscreen Liquid Glass Apps Launchpad with 7 Smart Categories, Search, Downloads, Power & App Uninstaller.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use lumora_core::storage;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RegCloseKey, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
    GWLP_USERDATA, IDC_ARROW, IDC_HAND, LoadCursorW, MSG, PostQuitMessage, RegisterClassExW,
    SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SetCursor, SetForegroundWindow, SetWindowLongPtrW,
    ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_CHAR, WM_DESTROY,
    WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_SETCURSOR, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::glass::{d2d, draw_liquid_glass_panel, wallpaper_refraction_accent};
use crate::launcher::LauncherEntry;

static LAUNCHPAD_OPEN: AtomicBool = AtomicBool::new(false);

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[derive(Debug, Clone)]
struct UninstallEntry {
    name: String,
    publisher: String,
    uninstall_cmd: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LpCat {
    All = 0,
    Pinned = 1,
    Browsers = 2,
    DevAi = 3,
    Social = 4,
    Media = 5,
    Tools = 6,
    Uninstall = 7,
}

impl LpCat {
    const TABS: &'static [(LpCat, &'static str)] = &[
        (LpCat::All, "All Apps"),
        (LpCat::Pinned, "Pinned"),
        (LpCat::Browsers, "Browsers"),
        (LpCat::DevAi, "Dev & AI"),
        (LpCat::Social, "Social"),
        (LpCat::Media, "Media"),
        (LpCat::Tools, "Tools"),
        (LpCat::Uninstall, "Uninstaller"),
    ];
}

#[derive(Debug, Clone)]
enum LpAction {
    SelectCat(LpCat),
    RunApp(usize),
    RunUninstall(usize),
    OpenDownloads,
    PowerLock,
    Close,
}

struct LpState {
    query: String,
    cat: LpCat,
    apps: Vec<LauncherEntry>,
    uninstallers: Vec<UninstallEntry>,
    hits: Vec<(D2D_RECT_F, LpAction)>,
    hovered: Option<usize>,
    should_close: bool,
    rt_dc: ID2D1DCRenderTarget,
    rt: ID2D1RenderTarget,
    dw: IDWriteFactory,
    mem_dc: windows::Win32::Graphics::Gdi::HDC,
    w: i32,
    h: i32,
}

fn categorize_app(name: &str) -> LpCat {
    let l = name.to_ascii_lowercase();
    if l.contains("chrome") || l.contains("edge") || l.contains("firefox") || l.contains("brave") || l.contains("arc") || l.contains("opera") {
        LpCat::Browsers
    } else if l.contains("code") || l.contains("cursor") || l.contains("terminal") || l.contains("git") || l.contains("claude") || l.contains("docker") || l.contains("python") || l.contains("node") || l.contains("studio") || l.contains("rust") {
        LpCat::DevAi
    } else if l.contains("discord") || l.contains("whatsapp") || l.contains("telegram") || l.contains("slack") || l.contains("zoom") || l.contains("teams") {
        LpCat::Social
    } else if l.contains("spotify") || l.contains("vlc") || l.contains("obs") || l.contains("music") || l.contains("media") || l.contains("photoshop") || l.contains("premiere") || l.contains("blender") {
        LpCat::Media
    } else {
        LpCat::Tools
    }
}

fn discover_uninstallers() -> Vec<UninstallEntry> {
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_LOCAL_MACHINE, "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];
    for (root, path) in roots {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, PCWSTR(wide(path).as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
                continue;
            }
            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 128];
                let mut name_len = name_buf.len() as u32;
                if RegEnumKeyExW(hkey, idx, windows::core::PWSTR(name_buf.as_mut_ptr()), &mut name_len, None, windows::core::PWSTR::null(), None, None).is_err() {
                    break;
                }
                idx += 1;
                let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let mut sub = HKEY::default();
                if RegOpenKeyExW(hkey, PCWSTR(wide(&sub_name).as_ptr()), 0, KEY_READ, &mut sub).is_ok() {
                    let read_str = |val: &str| -> Option<String> {
                        let mut buf = [0u16; 512];
                        let mut sz = (buf.len() * 2) as u32;
                        let mut ty = REG_SZ;
                        if RegQueryValueExW(sub, PCWSTR(wide(val).as_ptr()), None, Some(&mut ty), Some(buf.as_mut_ptr().cast()), Some(&mut sz)).is_ok() {
                            let chars = (sz as usize / 2).saturating_sub(1);
                            return Some(String::from_utf16_lossy(&buf[..chars]));
                        }
                        None
                    };
                    if let (Some(dn), Some(uc)) = (read_str("DisplayName"), read_str("UninstallString")) {
                        let pub_s = read_str("Publisher").unwrap_or_default();
                        if !dn.trim().is_empty() && !uc.trim().is_empty() && !out.iter().any(|u: &UninstallEntry| u.name.eq_ignore_ascii_case(&dn)) {
                            out.push(UninstallEntry {
                                name: dn,
                                publisher: pub_s,
                                uninstall_cmd: uc,
                            });
                        }
                    }
                    let _ = RegCloseKey(sub);
                }
            }
            let _ = RegCloseKey(hkey);
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn toggle() {
    if LAUNCHPAD_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        run_launchpad_window();
        LAUNCHPAD_OPEN.store(false, Ordering::SeqCst);
    });
}

fn render_launchpad(hwnd: HWND, st: &mut LpState) {
    let settings = storage::load_settings();
    let cols = settings.resolved_colors();
    let rim = wallpaper_refraction_accent(&settings);
    let w = st.w as f32;
    let h = st.h as f32;
    st.hits.clear();

    unsafe {
        let _ = st.rt_dc.BindDC(st.mem_dc, &RECT { left: 0, top: 0, right: st.w, bottom: st.h });
        st.rt.BeginDraw();
        st.rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));

        // Outer Liquid Glass frosted overlay backdrop
        draw_liquid_glass_panel(
            &st.rt,
            D2D_RECT_F { left: 16.0, top: 16.0, right: w - 16.0, bottom: h - 16.0 },
            28.0,
            cols.bg,
            rim,
            cols.border,
            0.94,
            settings.glass_refraction,
        );

        let draw_txt = |txt: &str, rc: D2D_RECT_F, size: f32, bold: bool, align: i32, col: lumora_core::RgbaColor| {
            if let (Ok(fmt), Ok(br)) = (
                st.dw.CreateTextFormat(
                    PCWSTR(wide("Segoe UI Variable Display").as_ptr()),
                    None,
                    if bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_SEMI_BOLD },
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(wide("en-us").as_ptr()),
                ),
                st.rt.CreateSolidColorBrush(&d2d(col, 1.0), None),
            ) {
                let _ = fmt.SetTextAlignment(if align == 1 { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING });
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                st.rt.DrawText(&wide(txt), &fmt, &rc, &br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
        };

        // Header + Search pill
        draw_txt("LUMORA LAUNCHPAD", D2D_RECT_F { left: 44.0, top: 34.0, right: 290.0, bottom: 68.0 }, 18.0, true, 0, cols.fg);
        let search_rc = D2D_RECT_F { left: w * 0.5 - 210.0, top: 34.0, right: w * 0.5 + 210.0, bottom: 72.0 };
        draw_liquid_glass_panel(&st.rt, search_rc, 18.0, cols.bg, rim, cols.accent, 0.92, settings.glass_refraction);
        let q_lbl = if st.query.is_empty() {
            "Search apps or uninstaller...".to_string()
        } else {
            format!("{}|", st.query)
        };
        draw_txt(&q_lbl, D2D_RECT_F { left: search_rc.left + 16.0, right: search_rc.right - 16.0, ..search_rc }, 13.5, false, 1, if st.query.is_empty() { cols.secondary } else { cols.fg });

        // Top right quick buttons: Downloads, Lock, Close
        let dl_rc = D2D_RECT_F { left: w - 268.0, top: 36.0, right: w - 164.0, bottom: 68.0 };
        st.hits.push((dl_rc, LpAction::OpenDownloads));
        draw_liquid_glass_panel(&st.rt, dl_rc, 10.0, cols.bg, rim, cols.border, 0.85, 0.8);
        draw_txt("Downloads", dl_rc, 12.0, false, 1, cols.fg);

        let lk_rc = D2D_RECT_F { left: w - 154.0, top: 36.0, right: w - 84.0, bottom: 68.0 };
        st.hits.push((lk_rc, LpAction::PowerLock));
        draw_liquid_glass_panel(&st.rt, lk_rc, 10.0, cols.bg, rim, cols.border, 0.85, 0.8);
        draw_txt("Lock PC", lk_rc, 12.0, false, 1, cols.fg);

        let cl_rc = D2D_RECT_F { left: w - 74.0, top: 36.0, right: w - 38.0, bottom: 68.0 };
        st.hits.push((cl_rc, LpAction::Close));
        draw_liquid_glass_panel(&st.rt, cl_rc, 10.0, cols.bg, rim, cols.border, 0.85, 0.8);
        draw_txt("X", cl_rc, 12.5, true, 1, cols.fg);

        // 8 Category pills (7 Smart Categories + Built-in App Uninstaller)
        let cat_y = 88.0;
        let cw = 98.0;
        let total_cat_w = (LpCat::TABS.len() as f32) * (cw + 8.0) - 8.0;
        let mut cx = (w - total_cat_w) * 0.5;
        for &(c_id, lbl) in LpCat::TABS {
            let rc = D2D_RECT_F { left: cx, top: cat_y, right: cx + cw, bottom: cat_y + 30.0 };
            st.hits.push((rc, LpAction::SelectCat(c_id)));
            let act = st.cat == c_id;
            draw_liquid_glass_panel(
                &st.rt,
                rc,
                14.0,
                if act { cols.accent } else { cols.bg },
                rim,
                if act { cols.accent } else { cols.border },
                if act { 0.25 } else { 0.72 },
                0.9,
            );
            draw_txt(lbl, rc, 11.8, act, 1, if act { cols.fg } else { cols.secondary });
            cx += cw + 8.0;
        }

        // Grid area
        let gx0 = 54.0;
        let gy0 = 138.0;
        let cols_n = 6usize;
        let gap = 14.0;
        let tile_w = ((w - gx0 * 2.0) - gap * (cols_n as f32 - 1.0)) / cols_n as f32;
        let tile_h = 84.0;
        let ql = st.query.trim().to_ascii_lowercase();

        if st.cat == LpCat::Uninstall {
            let filtered: Vec<usize> = st
                .uninstallers
                .iter()
                .enumerate()
                .filter(|(_, u)| ql.is_empty() || u.name.to_ascii_lowercase().contains(&ql))
                .map(|(i, _)| i)
                .take(24)
                .collect();
            for (pos, idx) in filtered.into_iter().enumerate() {
                let r = pos / 3;
                let c = pos % 3;
                let uw = (w - gx0 * 2.0 - 28.0) / 3.0;
                let x = gx0 + (c as f32) * (uw + 14.0);
                let y = gy0 + (r as f32) * 56.0;
                let rc = D2D_RECT_F { left: x, top: y, right: x + uw, bottom: y + 48.0 };
                let hov = st.hovered == Some(st.hits.len());
                st.hits.push((rc, LpAction::RunUninstall(idx)));
                draw_liquid_glass_panel(&st.rt, rc, 12.0, cols.bg, rim, if hov { cols.accent } else { cols.border }, 0.85, 0.9);
                let u = &st.uninstallers[idx];
                draw_txt(&u.name, D2D_RECT_F { left: rc.left + 12.0, top: rc.top + 4.0, right: rc.right - 88.0, bottom: rc.top + 26.0 }, 12.2, true, 0, cols.fg);
                draw_txt(&u.publisher, D2D_RECT_F { left: rc.left + 12.0, top: rc.top + 24.0, right: rc.right - 88.0, bottom: rc.top + 44.0 }, 10.2, false, 0, cols.secondary);
                draw_txt("Uninstall", D2D_RECT_F { left: rc.right - 84.0, top: rc.top, right: rc.right - 10.0, bottom: rc.bottom }, 11.2, true, 1, cols.accent);
            }
        } else {
            let pinned_targets: [&str; 6] = ["files", "explorer", "edge", "terminal", "code", "settings"];
            let filtered: Vec<usize> = st
                .apps
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    if !ql.is_empty() && !a.label.to_ascii_lowercase().contains(&ql) {
                        return false;
                    }
                    match st.cat {
                        LpCat::All => true,
                        LpCat::Pinned => {
                            let low = a.label.to_ascii_lowercase();
                            pinned_targets.iter().any(|p| low.contains(p))
                        }
                        cat => categorize_app(&a.label) == cat,
                    }
                })
                .map(|(i, _)| i)
                .take(30)
                .collect();

            for (pos, idx) in filtered.into_iter().enumerate() {
                let r = pos / cols_n;
                let c = pos % cols_n;
                let x = gx0 + (c as f32) * (tile_w + gap);
                let y = gy0 + (r as f32) * (tile_h + gap);
                let rc = D2D_RECT_F { left: x, top: y, right: x + tile_w, bottom: y + tile_h };
                let hov = st.hovered == Some(st.hits.len());
                st.hits.push((rc, LpAction::RunApp(idx)));
                draw_liquid_glass_panel(
                    &st.rt,
                    rc,
                    16.0,
                    cols.bg,
                    rim,
                    if hov { cols.accent } else { cols.border },
                    if hov { 0.96 } else { 0.82 },
                    settings.glass_refraction,
                );
                let app = &st.apps[idx];
                let badge: String = app.label.chars().take(2).collect::<String>().to_uppercase();
                let icon_rc = D2D_RECT_F { left: x + tile_w * 0.5 - 19.0, top: y + 12.0, right: x + tile_w * 0.5 + 19.0, bottom: y + 50.0 };
                draw_liquid_glass_panel(&st.rt, icon_rc, 11.0, cols.accent, rim, cols.accent, 0.24, 0.8);
                draw_txt(&badge, icon_rc, 14.0, true, 1, cols.fg);
                draw_txt(&app.label, D2D_RECT_F { left: x + 6.0, top: y + 54.0, right: x + tile_w - 6.0, bottom: y + tile_h - 6.0 }, 11.2, false, 1, cols.fg);
            }
        }

        let _ = st.rt.EndDraw(None, None);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&POINT { x: 48, y: 48 }),
            Some(&SIZE { cx: st.w, cy: st.h }),
            st.mem_dc,
            Some(&POINT { x: 0, y: 0 }),
            windows::Win32::Foundation::COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
    }
}

unsafe extern "system" fn lp_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LpState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;
    match msg {
        WM_SETCURSOR => {
            if let Ok(hc) = LoadCursorW(None, if st.hovered.is_some() { IDC_HAND } else { IDC_ARROW }) {
                let _ = SetCursor(hc);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let hov = st.hits.iter().position(|(r, _)| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom);
            if st.hovered != hov {
                st.hovered = hov;
                render_launchpad(hwnd, st);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
            } else if vk == VK_BACK.0 {
                st.query.pop();
                render_launchpad(hwnd, st);
            } else if vk == VK_RETURN.0 {
                if let Some((_, LpAction::RunApp(idx))) = st.hits.iter().find(|(_, a)| matches!(a, LpAction::RunApp(_))).cloned() {
                    if let Some(a) = st.apps.get(idx) {
                        let _ = ShellExecuteW(None, PCWSTR(wide("open").as_ptr()), PCWSTR(wide(&a.target).as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
                    }
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32) {
                if !c.is_control() && st.query.len() < 36 {
                    st.query.push(c);
                    render_launchpad(hwnd, st);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Some((_, act)) = st.hits.iter().find(|(r, _)| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom).cloned() {
                match act {
                    LpAction::SelectCat(c) => {
                        st.cat = c;
                        render_launchpad(hwnd, st);
                    }
                    LpAction::RunApp(idx) => {
                        if let Some(a) = st.apps.get(idx) {
                            crate::launcher::execute_launcher_entry(a);
                        }
                        st.should_close = true;
                    }
                    LpAction::RunUninstall(idx) => {
                        if let Some(u) = st.uninstallers.get(idx) {
                            let _ = std::process::Command::new("cmd").args(["/C", &u.uninstall_cmd]).creation_flags(0x0800_0000).spawn();
                        }
                        st.should_close = true;
                    }
                    LpAction::OpenDownloads => {
                        let dl = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string())).join("Downloads");
                        let _ = ShellExecuteW(None, PCWSTR(wide("open").as_ptr()), PCWSTR(wide(&dl.to_string_lossy()).as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOW);
                        st.should_close = true;
                    }
                    LpAction::PowerLock => {
                        let _ = std::process::Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).spawn();
                        st.should_close = true;
                    }
                    LpAction::Close => st.should_close = true,
                }
                if st.should_close {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_launchpad_window() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = wide("LumoraLaunchpadWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(lp_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let w = (sw - 96).max(800);
        let h = (sh - 96).max(560);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(wide("Lumora Launchpad").as_ptr()),
            WS_POPUP,
            48,
            48,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
        let rt_dc: ID2D1DCRenderTarget = d2d
            .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            })
            .unwrap();
        let rt: ID2D1RenderTarget = rt_dc.cast().unwrap();
        let mem_dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(
            mem_dc,
            &BITMAPINFO {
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
            },
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        )
        .unwrap_or_default();
        let _ = SelectObject(mem_dc, dib);

        let apps = crate::launcher::discover_installed_apps();
        let uninstallers = discover_uninstallers();
        let st_box = Box::new(LpState {
            query: String::new(),
            cat: LpCat::All,
            apps,
            uninstallers,
            hits: Vec::new(),
            hovered: None,
            should_close: false,
            rt_dc,
            rt,
            dw,
            mem_dc,
            w,
            h,
        });
        let raw_ptr = Box::into_raw(st_box);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);
        render_launchpad(hwnd, &mut *raw_ptr);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Box::from_raw(raw_ptr);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
    }
}
