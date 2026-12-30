use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumora_core::{PRODUCT_NAME, PRODUCT_VERSION, storage, updater};
use windows::Foundation::Numerics::Matrix3x2;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_WRAP,
    DWriteCreateFactory, IDWriteFactory,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, HBITMAP, HDC,
    InvalidateRect, PAINTSTRUCT, SRCCOPY, ScreenToClient, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetSystemMetrics, GWLP_USERDATA, HTCAPTION, HTCLIENT, IDC_ARROW, LoadCursorW, MSG, PM_REMOVE,
    PeekMessageW, PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SetTimer,
    SetWindowLongPtrW, GetWindowLongPtrW, TranslateMessage, WM_CREATE, WM_DESTROY, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_QUIT, WM_TIMER, WNDCLASSEXW, WS_POPUP,
};

const W_DLG: f32 = 420.0;
const H_DLG: f32 = 228.0;

#[derive(Clone)]
struct DialogState {
    version: String,
    download_url: String,
    downloading: bool,
    progress: f32,
    status_text: String,
    error_text: Option<String>,
    later_rect: D2D_RECT_F,
    download_rect: D2D_RECT_F,
    hover_later: bool,
    hover_download: bool,
}

pub fn spawn_background_update_check() {
    if storage::is_store_packaged() {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(6));
        let settings = storage::load_settings();
        if !settings.auto_check_updates {
            return;
        }
        let Some(info) = updater::check_latest_github_release(PRODUCT_VERSION) else {
            return;
        };
        if info.version == settings.skipped_update_version {
            return;
        }
        let portable = storage::is_portable_mode();
        let chosen_url = if portable {
            info.portable_url.clone().or(info.setup_url.clone())
        } else {
            info.setup_url.clone()
        };
        let Some(url) = chosen_url else {
            return;
        };
        show_update_dialog(&info.version, &url);
    });
}

pub fn show_update_dialog(new_version: &str, download_url: &str) {
    let state = Arc::new(Mutex::new(DialogState {
        version: new_version.to_string(),
        download_url: download_url.to_string(),
        downloading: false,
        progress: 0.0,
        status_text: format!("Lumora Island v{new_version} is ready to install."),
        error_text: None,
        later_rect: D2D_RECT_F {
            left: 90.0,
            top: 158.0,
            right: 198.0,
            bottom: 196.0,
        },
        download_rect: D2D_RECT_F {
            left: 212.0,
            top: 158.0,
            right: 332.0,
            bottom: 196.0,
        },
        hover_later: false,
        hover_download: false,
    }));

    struct DlgCtx {
        _d2d: ID2D1Factory,
        dwrite: IDWriteFactory,
        dc_target: ID2D1DCRenderTarget,
        rt: ID2D1RenderTarget,
        mem_dc: HDC,
        dib: HBITMAP,
        dib_w: i32,
        dib_h: i32,
        dpi: f32,
        state: Arc<Mutex<DialogState>>,
    }

    unsafe impl Send for DlgCtx {}
    unsafe impl Sync for DlgCtx {}

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn c(hex: u32, a: f32) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: ((hex >> 16) & 0xFF) as f32 / 255.0,
            g: ((hex >> 8) & 0xFF) as f32 / 255.0,
            b: (hex & 0xFF) as f32 / 255.0,
            a,
        }
    }

    unsafe fn paint_dlg(hwnd: HWND, ctx: &mut DlgCtx) {
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let cw = (rc.right - rc.left).max(1);
        let ch = (rc.bottom - rc.top).max(1);
        let dpi = GetDpiForWindow(hwnd) as f32;
        ctx.dpi = (dpi / 96.0).max(1.0);

        if ctx.mem_dc.is_invalid() || ctx.dib_w != cw || ctx.dib_h != ch {
            if !ctx.dib.is_invalid() {
                let _ = DeleteObject(ctx.dib);
                ctx.dib = HBITMAP::default();
            }
            if !ctx.mem_dc.is_invalid() {
                let _ = DeleteDC(ctx.mem_dc);
                ctx.mem_dc = HDC::default();
            }
            let mdc = CreateCompatibleDC(None);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: cw,
                    biHeight: -ch,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(mdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                SelectObject(mdc, bmp);
                ctx.mem_dc = mdc;
                ctx.dib = bmp;
                ctx.dib_w = cw;
                ctx.dib_h = ch;
            }
        }

        let bind_rc = RECT { left: 0, top: 0, right: cw, bottom: ch };
        if ctx.dc_target.BindDC(ctx.mem_dc, &bind_rc).is_err() {
            return;
        }

        let st = ctx.state.lock().unwrap().clone();
        ctx.rt.BeginDraw();
        ctx.rt.SetTransform(&Matrix3x2 {
            M11: ctx.dpi,
            M12: 0.0,
            M21: 0.0,
            M22: ctx.dpi,
            M31: 0.0,
            M32: 0.0,
        });
        ctx.rt.Clear(Some(&c(0x070B14, 1.0)));

        if let Ok(bd) = ctx.rt.CreateSolidColorBrush(&c(0x22D3EE, 0.35), None) {
            ctx.rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: 1.0,
                        top: 1.0,
                        right: W_DLG - 1.0,
                        bottom: H_DLG - 1.0,
                    },
                    radiusX: 14.0,
                    radiusY: 14.0,
                },
                &bd,
                1.0,
                None,
            );
        }

        let draw_txt = |text: &str, r: D2D_RECT_F, size: f32, bold: bool, col: D2D1_COLOR_F| {
            let wt = if bold {
                DWRITE_FONT_WEIGHT_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            };
            let fam = wide("Segoe UI Variable Text");
            let loc = wide("en-us");
            if let Ok(fmt) = ctx.dwrite.CreateTextFormat(
                PCWSTR(fam.as_ptr()),
                None,
                wt,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(loc.as_ptr()),
            ) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                if let Ok(br) = ctx.rt.CreateSolidColorBrush(&col, None) {
                    let tw = wide(text);
                    ctx.rt.DrawText(
                        &tw[..tw.len() - 1],
                        &fmt,
                        &r,
                        &br,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        };

        let title = if st.downloading {
            "Downloading Update"
        } else {
            "Update Available"
        };
        draw_txt(
            title,
            D2D_RECT_F { left: 24.0, top: 28.0, right: W_DLG - 24.0, bottom: 62.0 },
            20.0,
            true,
            c(0xF8FAFC, 1.0),
        );

        let body_msg = st.error_text.as_deref().unwrap_or(&st.status_text);
        draw_txt(
            body_msg,
            D2D_RECT_F { left: 28.0, top: 68.0, right: W_DLG - 28.0, bottom: 118.0 },
            13.5,
            false,
            if st.error_text.is_some() { c(0xFCA5A5, 1.0) } else { c(0xCBD5E1, 1.0) },
        );

        if st.downloading {
            let track = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: 56.0, top: 138.0, right: W_DLG - 56.0, bottom: 148.0 },
                radiusX: 5.0,
                radiusY: 5.0,
            };
            if let Ok(tbr) = ctx.rt.CreateSolidColorBrush(&c(0x162033, 1.0), None) {
                ctx.rt.FillRoundedRectangle(&track, &tbr);
            }
            let fw = ((W_DLG - 112.0) * st.progress.clamp(0.04, 1.0)).max(8.0);
            if let Ok(fbr) = ctx.rt.CreateSolidColorBrush(&c(0x22D3EE, 1.0), None) {
                ctx.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: 56.0, top: 138.0, right: 56.0 + fw, bottom: 148.0 },
                        radiusX: 5.0,
                        radiusY: 5.0,
                    },
                    &fbr,
                );
            }
        } else {
            // Later button
            let lcol = if st.hover_later { 0x1E293B } else { 0x131B2E };
            if let (Ok(bg), Ok(bd)) = (
                ctx.rt.CreateSolidColorBrush(&c(lcol, 1.0), None),
                ctx.rt.CreateSolidColorBrush(&c(0x475569, 0.7), None),
            ) {
                let rr = D2D1_ROUNDED_RECT { rect: st.later_rect, radiusX: 10.0, radiusY: 10.0 };
                ctx.rt.FillRoundedRectangle(&rr, &bg);
                ctx.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
            }
            draw_txt("Later", st.later_rect, 13.0, true, c(0xE2E8F0, 1.0));

            // Download Now button
            let dcol = if st.hover_download { 0x2970FF } else { 0x1D63FF };
            if let Ok(bg) = ctx.rt.CreateSolidColorBrush(&c(dcol, 1.0), None) {
                let rr = D2D1_ROUNDED_RECT { rect: st.download_rect, radiusX: 10.0, radiusY: 10.0 };
                ctx.rt.FillRoundedRectangle(&rr, &bg);
            }
            draw_txt("Download Now", st.download_rect, 13.0, true, c(0xFFFFFF, 1.0));
        }

        let _ = ctx.rt.EndDraw(None, None);
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let _ = BitBlt(hdc, 0, 0, cw, ch, ctx.mem_dc, 0, 0, SRCCOPY);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn dlg_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DlgCtx;
        if msg == WM_CREATE {
            return LRESULT(0);
        }
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let ctx = &mut *ptr;
        match msg {
            WM_PAINT => {
                paint_dlg(hwnd, ctx);
                LRESULT(0)
            }
            WM_TIMER => {
                let _ = InvalidateRect(hwnd, None, false);
                LRESULT(0)
            }
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: (lparam.0 & 0xFFFF) as i16 as i32,
                    y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);
                let x = pt.x as f32 / ctx.dpi;
                let y = pt.y as f32 / ctx.dpi;
                if y < 44.0 && x < W_DLG - 16.0 {
                    LRESULT(HTCAPTION as isize)
                } else {
                    LRESULT(HTCLIENT as isize)
                }
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.dpi;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.dpi;
                let mut st = ctx.state.lock().unwrap();
                let hl = x >= st.later_rect.left && x <= st.later_rect.right && y >= st.later_rect.top && y <= st.later_rect.bottom;
                let hd = x >= st.download_rect.left && x <= st.download_rect.right && y >= st.download_rect.top && y <= st.download_rect.bottom;
                if st.hover_later != hl || st.hover_download != hd {
                    st.hover_later = hl;
                    st.hover_download = hd;
                    let _ = InvalidateRect(hwnd, None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.dpi;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.dpi;
                let (clicked_later, clicked_dl, dl_url, ver) = {
                    let st = ctx.state.lock().unwrap();
                    if st.downloading {
                        return LRESULT(0);
                    }
                    let l = x >= st.later_rect.left && x <= st.later_rect.right && y >= st.later_rect.top && y <= st.later_rect.bottom;
                    let d = x >= st.download_rect.left && x <= st.download_rect.right && y >= st.download_rect.top && y <= st.download_rect.bottom;
                    (l, d, st.download_url.clone(), st.version.clone())
                };
                if clicked_later {
                    let mut s = storage::load_settings();
                    s.skipped_update_version = ver;
                    let _ = storage::save_settings(&s);
                    let _ = DestroyWindow(hwnd);
                } else if clicked_dl {
                    let st_arc = Arc::clone(&ctx.state);
                    {
                        let mut st = st_arc.lock().unwrap();
                        st.downloading = true;
                        st.progress = 0.05;
                        st.error_text = None;
                        st.status_text = format!("Downloading {PRODUCT_NAME} v{ver}...");
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                    let hwnd_raw = hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let tmp = std::env::temp_dir().join(format!("LumoraIsland-Update-{ver}.exe"));
                        let res = updater::download_update_binary(&dl_url, &tmp, |got, total| {
                            if let Some(tot) = total {
                                if tot > 0 {
                                    let mut st = st_arc.lock().unwrap();
                                    st.progress = (got as f32 / tot as f32).clamp(0.05, 0.99);
                                    st.status_text = format!(
                                        "Downloading {PRODUCT_NAME} v{ver}... {}%",
                                        (st.progress * 100.0).round() as i32
                                    );
                                }
                            }
                        });
                        match res {
                            Ok(()) => {
                                {
                                    let mut st = st_arc.lock().unwrap();
                                    st.progress = 1.0;
                                    st.status_text = format!("Starting installer for v{ver}...");
                                }
                                if storage::is_portable_mode() {
                                    if let Ok(cur_exe) = std::env::current_exe() {
                                        let bat = std::env::temp_dir().join("lumora_portable_swap.cmd");
                                        let script = format!(
                                            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmove /y \"{}\" \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
                                            tmp.display(),
                                            cur_exe.display(),
                                            cur_exe.display()
                                        );
                                        let _ = std::fs::write(&bat, script);
                                        let _ = std::process::Command::new("cmd")
                                            .args(["/C", &bat.to_string_lossy()])
                                            .spawn();
                                    }
                                } else {
                                    let _ = std::process::Command::new(&tmp)
                                        .args(["--auto-update", "--relaunch"])
                                        .spawn();
                                }
                                std::process::exit(0);
                            }
                            Err(err) => {
                                let mut st = st_arc.lock().unwrap();
                                st.downloading = false;
                                st.error_text = Some(err);
                                let _ = hwnd_raw;
                            }
                        }
                    });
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

    unsafe {
        let Ok(d2d): windows::core::Result<ID2D1Factory> =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
        else {
            return;
        };
        let Ok(dwrite): windows::core::Result<IDWriteFactory> =
            DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
        else {
            return;
        };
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
        let Ok(dc_target) = d2d.CreateDCRenderTarget(&props) else {
            return;
        };
        let Ok(rt): windows::core::Result<ID2D1RenderTarget> = dc_target.cast() else {
            return;
        };

        let cls = wide("LumoraUpdateDialog");
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dlg_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let wpx = W_DLG as i32;
        let hpx = H_DLG as i32;
        let title_w = wide("Lumora Island Update");
        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            (sx - wpx) / 2,
            (sy - hpx) / 2,
            wpx,
            hpx,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as _, 4);
        let corner: i32 = 2;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const i32 as _, 4);

        let ctx = Box::new(DlgCtx {
            _d2d: d2d,
            dwrite,
            dc_target,
            rt,
            mem_dc: HDC::default(),
            dib: HBITMAP::default(),
            dib_w: 0,
            dib_h: 0,
            dpi: 1.0,
            state,
        });
        let raw_ctx = Box::into_raw(ctx);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ctx as isize);
        let _ = SetTimer(hwnd, 1, 80, None);
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    let _ = Box::from_raw(raw_ctx);
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
