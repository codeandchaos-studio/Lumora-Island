#![windows_subsystem = "windows"]

mod ops;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use lumora_core::{PRODUCT_NAME, PRODUCT_TAGLINE, PRODUCT_VERSION, STUDIO_NAME};
use ops::{
    InstallOptions, active_uninstall_dir, available_disk_bytes, default_install_dir,
    estimated_required_bytes, is_already_installed, perform_install, perform_uninstall,
    pick_install_folder,
};
use windows::Foundation::Numerics::Matrix3x2;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
    D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget,
    ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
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
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetSystemMetrics, GWLP_USERDATA, HTCAPTION, HTCLIENT, ICON_BIG, ICON_SMALL,
    IDC_ARROW, LoadCursorW, LR_DEFAULTCOLOR, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage,
    RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_MINIMIZE, SW_SHOW, SWP_NOMOVE, SWP_NOZORDER,
    SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    WM_DESTROY, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_SETICON, WM_TIMER,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_POPUP,
};

const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/lumora-icon-128.png");

const WIN_W: f32 = 590.0;
const WIN_H_BASE: f32 = 412.0;
const WIN_H_INSTALL_OPTS: f32 = 602.0;
const WIN_H_UNINSTALL_OPTS: f32 = 504.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WizardMode {
    Install,
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WizardStage {
    Ready,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitId {
    Minimize,
    Close,
    PrimaryAction,
    ToggleOptions,
    BrowseFolder,
    CheckDesktop,
    CheckStartMenu,
    CheckStartup,
    CheckStartNow,
    CheckRemoveData,
    DoneClose,
}

struct WizardState {
    mode: WizardMode,
    stage: WizardStage,
    is_update: bool,
    auto_update: bool,
    relaunch_after: bool,
    auto_close_at: Option<Instant>,
    options_open: bool,
    cur_height: f32,
    install_opts: InstallOptions,
    remove_user_data: bool,
    required_label: String,
    available_label: String,
    progress: f32,
    phase: String,
    detail: String,
    error_text: Option<String>,
    hovered: Option<HitId>,
    hits: Vec<(D2D_RECT_F, HitId)>,
    started_at: Instant,
}

struct SetupUi {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1RenderTarget,
    dc_rt: ID2D1DCRenderTarget,
    mem_dc: HDC,
    dib: HBITMAP,
    dib_w: i32,
    dib_h: i32,
    round_stroke: Option<ID2D1StrokeStyle>,
    icon_bmp: Option<ID2D1Bitmap>,
    dpi_scale: f32,
}

fn c(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else {
        format!("{:.1} MB", (bytes as f64 / MB).max(0.1))
    }
}

fn decode_png_to_d2d(rt: &ID2D1RenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        converter.GetSize(&mut w, &mut h).ok()?;
        let stride = w * 4;
        let mut pixels = vec![0u8; (stride * h) as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        rt.CreateBitmap(
            D2D_SIZE_U { width: w, height: h },
            Some(pixels.as_ptr().cast()),
            stride,
            &props,
        )
        .ok()
    }
}

impl SetupUi {
    fn new(hwnd: HWND) -> windows::core::Result<Self> {
        unsafe {
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            let dpi_scale = dpi / 96.0;

            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 2.0,
                ..Default::default()
            };
            let round_stroke = d2d.CreateStrokeStyle(&stroke_props, None).ok();

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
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
            let dc_rt = d2d.CreateDCRenderTarget(&rt_props)?;
            let rt: ID2D1RenderTarget = dc_rt.cast()?;
            let mem_dc = CreateCompatibleDC(HDC::default());
            let icon_bmp = decode_png_to_d2d(&rt, ICON_PNG);

            Ok(Self {
                d2d,
                dwrite,
                rt,
                dc_rt,
                mem_dc,
                dib: HBITMAP::default(),
                dib_w: 0,
                dib_h: 0,
                round_stroke,
                icon_bmp,
                dpi_scale,
            })
        }
    }

    fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.dib_w == w && self.dib_h == h && !self.dib.is_invalid() {
            return true;
        }
        unsafe {
            if !self.dib.is_invalid() {
                let _ = DeleteObject(self.dib);
                self.dib = HBITMAP::default();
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
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                SelectObject(self.mem_dc, bmp);
                self.dib = bmp;
                self.dib_w = w;
                self.dib_h = h;
                let rc = RECT { left: 0, top: 0, right: w, bottom: h };
                return self.dc_rt.BindDC(self.mem_dc, &rc).is_ok();
            }
        }
        false
    }

    fn resize_target(&mut self, hwnd: HWND) {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let _ = self.ensure_surface(rc.right - rc.left, rc.bottom - rc.top);
        }
    }

    fn fmt(
        &self,
        family: &str,
        size: f32,
        weight: u32,
        align: u32,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let fam = wide(family);
        let loc = wide("en-US");
        let w = match weight {
            2 => DWRITE_FONT_WEIGHT_BOLD,
            1 => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            _ => DWRITE_FONT_WEIGHT_NORMAL,
        };
        let a = match align {
            1 => DWRITE_TEXT_ALIGNMENT_CENTER,
            2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
            _ => DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        unsafe {
            let fmt = self.dwrite.CreateTextFormat(
                PCWSTR(fam.as_ptr()),
                None,
                w,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(loc.as_ptr()),
            )?;
            let _ = fmt.SetTextAlignment(a);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            Ok(fmt)
        }
    }

    fn measure_width(&self, family: &str, txt: &str, size: f32, weight: u32) -> f32 {
        let w = wide(txt);
        unsafe {
            if let Ok(fmt) = self.fmt(family, size, weight, 0) {
                if let Ok(layout) = self.dwrite.CreateTextLayout(
                    &w[..w.len().saturating_sub(1)],
                    &fmt,
                    WIN_W,
                    80.0,
                ) {
                    let mut metrics = std::mem::zeroed();
                    if layout.GetMetrics(&mut metrics).is_ok() {
                        return metrics.widthIncludingTrailingWhitespace;
                    }
                }
            }
        }
        180.0
    }

    fn draw_text(
        &self,
        family: &str,
        txt: &str,
        rect: D2D_RECT_F,
        size: f32,
        weight: u32,
        align: u32,
        color: D2D1_COLOR_F,
    ) {
        let w = wide(txt);
        unsafe {
            if let (Ok(fmt), Ok(br)) = (
                self.fmt(family, size, weight, align),
                self.rt.CreateSolidColorBrush(&color, None),
            ) {
                self.rt.DrawText(
                    &w[..w.len().saturating_sub(1)],
                    &fmt,
                    &rect,
                    &br,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    unsafe fn fill_radial_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, inner: D2D1_COLOR_F) {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: inner },
            D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { a: 0.0, ..inner } },
        ];
        if let Ok(coll) = self
            .rt
            .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        {
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F { x: cx, y: cy },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rx,
                radiusY: ry,
            };
            if let Ok(rg) = self.rt.CreateRadialGradientBrush(&props, None, &coll) {
                self.rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: rx,
                        radiusY: ry,
                    },
                    &rg,
                );
            }
        }
    }

    unsafe fn draw_vector_check(&self, cx: f32, cy: f32, scale: f32, color: D2D1_COLOR_F, stroke: f32) {
        if let Ok(br) = self.rt.CreateSolidColorBrush(&color, None) {
            let p1 = D2D_POINT_2F { x: cx - 4.2 * scale, y: cy + 0.3 * scale };
            let p2 = D2D_POINT_2F { x: cx - 1.2 * scale, y: cy + 3.4 * scale };
            let p3 = D2D_POINT_2F { x: cx + 4.4 * scale, y: cy - 3.2 * scale };
            self.rt.DrawLine(p1, p2, &br, stroke, self.round_stroke.as_ref());
            self.rt.DrawLine(p2, p3, &br, stroke, self.round_stroke.as_ref());
        }
    }

    unsafe fn draw_checkbox(&self, x: f32, y: f32, checked: bool) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + 18.0,
                bottom: y + 18.0,
            },
            radiusX: 5.5,
            radiusY: 5.5,
        };
        if let (Ok(bg), Ok(bd)) = (
            self.rt
                .CreateSolidColorBrush(&c(if checked { 0x1D63FF } else { 0x070B13 }, 1.0), None),
            self.rt
                .CreateSolidColorBrush(&c(if checked { 0x22D3EE } else { 0x334155 }, 0.9), None),
        ) {
            self.rt.FillRoundedRectangle(&rr, &bg);
            self.rt.DrawRoundedRectangle(&rr, &bd, 1.1, None);
        }
        if checked {
            self.draw_vector_check(x + 9.0, y + 9.0, 0.92, c(0xFFFFFF, 1.0), 1.9);
        }
    }

    unsafe fn draw_cta_button(
        &self,
        rect: D2D_RECT_F,
        label: &str,
        danger: bool,
        secondary: bool,
        hovered: bool,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: 12.0,
            radiusY: 12.0,
        };
        if secondary {
            if let (Ok(bg), Ok(bd)) = (
                self.rt.CreateSolidColorBrush(&c(if hovered { 0x17233B } else { 0x0F172A }, 0.95), None),
                self.rt.CreateSolidColorBrush(&c(0x38BDF8, 0.3), None),
            ) {
                self.rt.FillRoundedRectangle(&rr, &bg);
                self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
            }
            self.draw_text("Segoe UI Variable Text", label, rect, 13.0, 1, 1, c(0xE2E8F0, 1.0));
            return;
        }

        let (c_left, c_right, glow_col) = if danger {
            (
                if hovered { 0xEF4444 } else { 0xDC2626 },
                if hovered { 0xDC2626 } else { 0xB91C1C },
                0xEF4444,
            )
        } else {
            (
                if hovered { 0x2563EB } else { 0x1D63FF },
                if hovered { 0x0EA5E9 } else { 0x0284C7 },
                0x1D63FF,
            )
        };

        self.fill_radial_glow(
            (rect.left + rect.right) * 0.5,
            (rect.top + rect.bottom) * 0.5 + 4.0,
            (rect.right - rect.left) * 0.62,
            28.0,
            c(glow_col, if hovered { 0.34 } else { 0.24 }),
        );

        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: c(c_left, 1.0) },
            D2D1_GRADIENT_STOP { position: 1.0, color: c(c_right, 1.0) },
        ];
        if let Ok(coll) = self
            .rt
            .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
        {
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: rect.left, y: rect.top },
                endPoint: D2D_POINT_2F { x: rect.right, y: rect.bottom },
            };
            if let Ok(lg) = self.rt.CreateLinearGradientBrush(&props, None, &coll) {
                self.rt.FillRoundedRectangle(&rr, &lg);
            }
        }
        if let Ok(bd) = self.rt.CreateSolidColorBrush(&c(if danger { 0xFCA5A5 } else { 0x38BDF8 }, 0.45), None) {
            self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        }
        self.draw_text("Segoe UI Variable Text", label, rect, 13.5, 2, 1, c(0xFFFFFF, 1.0));
    }

    fn render(&mut self, hwnd: HWND, state: &mut WizardState) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let pix_w = (rc.right - rc.left).max(1);
        let pix_h = (rc.bottom - rc.top).max(1);
        if !self.ensure_surface(pix_w, pix_h) {
            return;
        }
        state.hits.clear();
        let h = state.cur_height;
        unsafe {
            let _ = &self.d2d;
            self.rt.BeginDraw();
            let mtx = Matrix3x2 {
                M11: self.dpi_scale,
                M12: 0.0,
                M21: 0.0,
                M22: self.dpi_scale,
                M31: 0.0,
                M32: 0.0,
            };
            self.rt.SetTransform(&mtx);

            // Deep Lumora Obsidian base with soft ambient cobalt and cyan radial glows
            self.rt.Clear(Some(&c(0x060912, 1.0)));
            self.fill_radial_glow(92.0, 56.0, 240.0, 175.0, c(0x1D63FF, 0.24));
            self.fill_radial_glow(WIN_W - 60.0, h - 70.0, 250.0, 180.0, c(0x22D3EE, 0.16));
            self.fill_radial_glow(WIN_W * 0.5, 110.0, 210.0, 130.0, c(0x0EA5E9, 0.09));

            // Quiet minimal top bar (top-left title, top-right minimize & close vectors)
            let top_title = if state.mode == WizardMode::Uninstall {
                "Lumora Island Uninstaller"
            } else if state.auto_update {
                "Lumora Island Updater"
            } else {
                "Lumora Island Setup"
            };
            self.draw_text(
                "Segoe UI Variable Text",
                top_title,
                D2D_RECT_F { left: 20.0, top: 10.0, right: 300.0, bottom: 34.0 },
                11.8,
                0,
                0,
                c(0x94A3B8, 0.92),
            );

            let min_rc = D2D_RECT_F { left: WIN_W - 76.0, top: 8.0, right: WIN_W - 46.0, bottom: 36.0 };
            let cls_rc = D2D_RECT_F { left: WIN_W - 42.0, top: 8.0, right: WIN_W - 12.0, bottom: 36.0 };
            state.hits.push((min_rc, HitId::Minimize));
            state.hits.push((cls_rc, HitId::Close));

            if state.hovered == Some(HitId::Minimize) {
                if let Ok(hbg) = self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.14), None) {
                    self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: min_rc, radiusX: 7.0, radiusY: 7.0 }, &hbg);
                }
            }
            if state.hovered == Some(HitId::Close) {
                if let Ok(hbg) = self.rt.CreateSolidColorBrush(&c(0xEF4444, 0.22), None) {
                    self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: cls_rc, radiusX: 7.0, radiusY: 7.0 }, &hbg);
                }
            }
            if let Ok(stroke_br) = self.rt.CreateSolidColorBrush(&c(0xCBD5E1, 0.92), None) {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: min_rc.left + 9.0, y: 22.0 },
                    D2D_POINT_2F { x: min_rc.right - 9.0, y: 22.0 },
                    &stroke_br,
                    1.35,
                    self.round_stroke.as_ref(),
                );
                self.rt.DrawLine(
                    D2D_POINT_2F { x: cls_rc.left + 9.5, y: 16.5 },
                    D2D_POINT_2F { x: cls_rc.right - 9.5, y: 27.5 },
                    &stroke_br,
                    1.35,
                    self.round_stroke.as_ref(),
                );
                self.rt.DrawLine(
                    D2D_POINT_2F { x: cls_rc.right - 9.5, y: 16.5 },
                    D2D_POINT_2F { x: cls_rc.left + 9.5, y: 27.5 },
                    &stroke_br,
                    1.35,
                    self.round_stroke.as_ref(),
                );
            }

            // Centered Lumora Icon Emblem
            let cx = WIN_W * 0.5;
            let pulse = if state.stage == WizardStage::Running {
                0.7 + 0.3 * (state.started_at.elapsed().as_secs_f32() * 3.0).sin()
            } else {
                0.55
            };
            self.fill_radial_glow(cx, 78.0, 62.0, 62.0, c(0x22D3EE, 0.26 * pulse));
            if let Some(ref icon) = self.icon_bmp {
                let icon_rc = D2D_RECT_F {
                    left: cx - 36.0,
                    top: 42.0,
                    right: cx + 36.0,
                    bottom: 114.0,
                };
                self.rt.DrawBitmap(
                    icon,
                    Some(&icon_rc),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }

            // Centered Title + Version Tag (mathematically centered as a lockup)
            let title_w = self.measure_width("Segoe UI Variable Display", PRODUCT_NAME, 27.0, 2);
            let badge_w = 50.0;
            let gap = 10.0;
            let start_x = cx - (title_w + gap + badge_w) * 0.5;
            self.draw_text(
                "Segoe UI Variable Display",
                PRODUCT_NAME,
                D2D_RECT_F { left: start_x, top: 126.0, right: start_x + title_w + 4.0, bottom: 164.0 },
                27.0,
                2,
                0,
                c(0xF8FAFC, 1.0),
            );
            let badge_left = start_x + title_w + gap;
            let badge_rc = D2D_RECT_F { left: badge_left, top: 136.0, right: badge_left + badge_w, bottom: 158.0 };
            if let (Ok(bbg), Ok(bbd)) = (
                self.rt.CreateSolidColorBrush(&c(0x1D63FF, 0.26), None),
                self.rt.CreateSolidColorBrush(&c(0x22D3EE, 0.38), None),
            ) {
                let rr = D2D1_ROUNDED_RECT { rect: badge_rc, radiusX: 8.0, radiusY: 8.0 };
                self.rt.FillRoundedRectangle(&rr, &bbg);
                self.rt.DrawRoundedRectangle(&rr, &bbd, 0.9, None);
            }
            self.draw_text(
                "Segoe UI Variable Text",
                PRODUCT_VERSION,
                badge_rc,
                11.5,
                2,
                1,
                c(0x7DD3FC, 1.0),
            );

            // Bold tagline + subtle studio credit
            self.draw_text(
                "Segoe UI Variable Text",
                PRODUCT_TAGLINE,
                D2D_RECT_F { left: 40.0, top: 170.0, right: WIN_W - 40.0, bottom: 194.0 },
                14.0,
                2,
                1,
                c(0xF1F5F9, 1.0),
            );
            self.draw_text(
                "Segoe UI Variable Text",
                &format!("Launched by {}", STUDIO_NAME),
                D2D_RECT_F { left: 40.0, top: 194.0, right: WIN_W - 40.0, bottom: 214.0 },
                12.5,
                0,
                1,
                c(0x94A3B8, 0.95),
            );

            // Stage body
            match state.stage {
                WizardStage::Ready => {
                    let msg = if state.mode == WizardMode::Uninstall {
                        format!(
                            "Lumora Island {} is installed on this PC.\nUninstall stops the notch and removes all app files cleanly.",
                            PRODUCT_VERSION
                        )
                    } else if state.is_update {
                        format!(
                            "Lumora Island {} is installed.\nSetup updates it cleanly; your themes, settings and layout stay as they are.",
                            PRODUCT_VERSION
                        )
                    } else {
                        format!(
                            "Lumora Island {} is ready to install.\nSetup activates the floating notch and Control Center locally on your PC.",
                            PRODUCT_VERSION
                        )
                    };
                    self.draw_text(
                        "Segoe UI Variable Text",
                        &msg,
                        D2D_RECT_F { left: 42.0, top: 222.0, right: WIN_W - 42.0, bottom: 266.0 },
                        12.5,
                        0,
                        1,
                        c(0xCBD5E1, 0.88),
                    );

                    // Primary centered CTA button (tactile rounded rectangle)
                    let cta_rc = D2D_RECT_F {
                        left: cx - 108.0,
                        top: 280.0,
                        right: cx + 108.0,
                        bottom: 322.0,
                    };
                    state.hits.push((cta_rc, HitId::PrimaryAction));
                    let cta_label = if state.mode == WizardMode::Uninstall {
                        "Uninstall"
                    } else if state.is_update {
                        "Update"
                    } else {
                        "Install"
                    };
                    self.draw_cta_button(
                        cta_rc,
                        cta_label,
                        state.mode == WizardMode::Uninstall,
                        false,
                        state.hovered == Some(HitId::PrimaryAction),
                    );

                    // Expandable "Options ^ / v" disclosure (mathematically centered as text + chevron)
                    let opt_lbl_w = self.measure_width("Segoe UI Variable Text", "Options", 12.5, 2);
                    let chev_w = 10.0;
                    let opt_gap = 6.0;
                    let opt_start = cx - (opt_lbl_w + opt_gap + chev_w) * 0.5;
                    let opt_rc = D2D_RECT_F {
                        left: opt_start - 12.0,
                        top: 334.0,
                        right: opt_start + opt_lbl_w + opt_gap + chev_w + 12.0,
                        bottom: 358.0,
                    };
                    state.hits.push((opt_rc, HitId::ToggleOptions));
                    let opt_col = if state.hovered == Some(HitId::ToggleOptions) {
                        c(0x38BDF8, 1.0)
                    } else {
                        c(0x22D3EE, 0.95)
                    };
                    self.draw_text(
                        "Segoe UI Variable Text",
                        "Options",
                        D2D_RECT_F { left: opt_start, top: 334.0, right: opt_start + opt_lbl_w + 4.0, bottom: 358.0 },
                        12.5,
                        2,
                        0,
                        opt_col,
                    );
                    if let Ok(cbr) = self.rt.CreateSolidColorBrush(&opt_col, None) {
                        let ax = opt_start + opt_lbl_w + opt_gap + 4.0;
                        let ay = 346.5;
                        if state.options_open {
                            self.rt.DrawLine(D2D_POINT_2F { x: ax - 4.0, y: ay + 2.0 }, D2D_POINT_2F { x: ax, y: ay - 2.0 }, &cbr, 1.7, self.round_stroke.as_ref());
                            self.rt.DrawLine(D2D_POINT_2F { x: ax, y: ay - 2.0 }, D2D_POINT_2F { x: ax + 4.0, y: ay + 2.0 }, &cbr, 1.7, self.round_stroke.as_ref());
                        } else {
                            self.rt.DrawLine(D2D_POINT_2F { x: ax - 4.0, y: ay - 2.0 }, D2D_POINT_2F { x: ax, y: ay + 2.0 }, &cbr, 1.7, self.round_stroke.as_ref());
                            self.rt.DrawLine(D2D_POINT_2F { x: ax, y: ay + 2.0 }, D2D_POINT_2F { x: ax + 4.0, y: ay - 2.0 }, &cbr, 1.7, self.round_stroke.as_ref());
                        }
                    }

                    // Expanded Options Drawer
                    if state.options_open {
                        let card_top = 368.0;
                        let card_bot = h - 46.0;
                        let card_rc = D2D_RECT_F { left: 32.0, top: card_top, right: WIN_W - 32.0, bottom: card_bot };
                        if let (Ok(cbg), Ok(cbd)) = (
                            self.rt.CreateSolidColorBrush(&c(0x0B101E, 0.88), None),
                            self.rt.CreateSolidColorBrush(&c(0x38BDF8, 0.22), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: card_rc, radiusX: 14.0, radiusY: 14.0 };
                            self.rt.FillRoundedRectangle(&rr, &cbg);
                            self.rt.DrawRoundedRectangle(&rr, &cbd, 1.0, None);
                        }

                        if state.mode == WizardMode::Install {
                            let p_rc = D2D_RECT_F { left: 48.0, top: card_top + 14.0, right: WIN_W - 146.0, bottom: card_top + 44.0 };
                            if let (Ok(pbg), Ok(pbd)) = (
                                self.rt.CreateSolidColorBrush(&c(0x05070D, 1.0), None),
                                self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.18), None),
                            ) {
                                let rr = D2D1_ROUNDED_RECT { rect: p_rc, radiusX: 8.0, radiusY: 8.0 };
                                self.rt.FillRoundedRectangle(&rr, &pbg);
                                self.rt.DrawRoundedRectangle(&rr, &pbd, 1.0, None);
                            }
                            self.draw_text(
                                "Consolas",
                                &state.install_opts.install_dir,
                                D2D_RECT_F { left: p_rc.left + 10.0, top: p_rc.top, right: p_rc.right - 8.0, bottom: p_rc.bottom },
                                11.0,
                                0,
                                0,
                                c(0xE2E8F0, 1.0),
                            );
                            let br_rc = D2D_RECT_F { left: WIN_W - 138.0, top: card_top + 14.0, right: WIN_W - 48.0, bottom: card_top + 44.0 };
                            state.hits.push((br_rc, HitId::BrowseFolder));
                            self.draw_cta_button(br_rc, "Change...", false, true, state.hovered == Some(HitId::BrowseFolder));

                            self.draw_text(
                                "Segoe UI Variable Text",
                                &format!("Required: {}   ·   Available: {}", state.required_label, state.available_label),
                                D2D_RECT_F { left: 48.0, top: card_top + 48.0, right: WIN_W - 48.0, bottom: card_top + 66.0 },
                                11.0,
                                0,
                                0,
                                c(0x94A3B8, 1.0),
                            );

                            let rows = [
                                (HitId::CheckDesktop, "Create Desktop Shortcut", state.install_opts.desktop_shortcut),
                                (HitId::CheckStartMenu, "Create Start Menu Entry", state.install_opts.start_menu),
                                (HitId::CheckStartup, "Launch Automatically on Windows Sign-In", state.install_opts.launch_at_startup),
                                (HitId::CheckStartNow, "Activate Notch Immediately", state.install_opts.start_now),
                            ];
                            for (i, (id, lbl, checked)) in rows.iter().enumerate() {
                                let ry = card_top + 74.0 + (i as f32) * 28.0;
                                let r_rc = D2D_RECT_F { left: 48.0, top: ry, right: WIN_W - 48.0, bottom: ry + 24.0 };
                                state.hits.push((r_rc, *id));
                                self.draw_checkbox(48.0, ry + 3.0, *checked);
                                self.draw_text(
                                    "Segoe UI Variable Text",
                                    lbl,
                                    D2D_RECT_F { left: 76.0, top: ry, right: WIN_W - 48.0, bottom: ry + 24.0 },
                                    12.0,
                                    1,
                                    0,
                                    c(0xF1F5F9, 1.0),
                                );
                            }
                        } else {
                            let ry = card_top + 18.0;
                            let r_rc = D2D_RECT_F { left: 48.0, top: ry, right: WIN_W - 48.0, bottom: ry + 26.0 };
                            state.hits.push((r_rc, HitId::CheckRemoveData));
                            self.draw_checkbox(48.0, ry + 4.0, state.remove_user_data);
                            self.draw_text(
                                "Segoe UI Variable Text",
                                "Also delete saved preferences (%LOCALAPPDATA%\\LumoraIsland)",
                                D2D_RECT_F { left: 76.0, top: ry, right: WIN_W - 48.0, bottom: ry + 26.0 },
                                12.0,
                                1,
                                0,
                                c(0xF1F5F9, 1.0),
                            );
                            self.draw_text(
                                "Consolas",
                                &format!("Folder: {}", state.install_opts.install_dir),
                                D2D_RECT_F { left: 48.0, top: card_top + 52.0, right: WIN_W - 48.0, bottom: card_top + 74.0 },
                                11.0,
                                0,
                                0,
                                c(0x64748B, 1.0),
                            );
                        }
                    }
                }
                WizardStage::Running => {
                    self.draw_text(
                        "Segoe UI Variable Text",
                        &state.phase,
                        D2D_RECT_F { left: 42.0, top: 224.0, right: WIN_W - 42.0, bottom: 248.0 },
                        13.5,
                        2,
                        1,
                        c(0xF1F5F9, 1.0),
                    );
                    self.draw_text(
                        "Segoe UI Variable Text",
                        &state.detail,
                        D2D_RECT_F { left: 42.0, top: 248.0, right: WIN_W - 42.0, bottom: 270.0 },
                        12.0,
                        0,
                        1,
                        c(0x94A3B8, 1.0),
                    );
                    let track = D2D_RECT_F { left: 96.0, top: 288.0, right: WIN_W - 96.0, bottom: 298.0 };
                    if let (Ok(t_br), Ok(f_br)) = (
                        self.rt.CreateSolidColorBrush(&c(0x0F172A, 1.0), None),
                        self.rt.CreateSolidColorBrush(&c(0x22D3EE, 1.0), None),
                    ) {
                        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: track, radiusX: 5.0, radiusY: 5.0 }, &t_br);
                        let fw = (track.right - track.left) * state.progress.clamp(0.0, 1.0);
                        if fw > 4.0 {
                            self.rt.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT { rect: D2D_RECT_F { right: track.left + fw, ..track }, radiusX: 5.0, radiusY: 5.0 },
                                &f_br,
                            );
                        }
                    }
                    self.draw_text(
                        "Segoe UI Variable Text",
                        &format!("{}%", (state.progress * 100.0).round() as i32),
                        D2D_RECT_F { left: 42.0, top: 308.0, right: WIN_W - 42.0, bottom: 332.0 },
                        12.0,
                        2,
                        1,
                        c(0x22D3EE, 1.0),
                    );
                }
                WizardStage::Done => {
                    let msg = if state.mode == WizardMode::Uninstall {
                        "Lumora Island has been completely removed from this PC."
                    } else if state.install_opts.start_now {
                        "Lumora Island is active at the top of your display."
                    } else {
                        "Lumora Island is installed and ready in your Start Menu."
                    };
                    self.draw_text(
                        "Segoe UI Variable Text",
                        msg,
                        D2D_RECT_F { left: 42.0, top: 228.0, right: WIN_W - 42.0, bottom: 266.0 },
                        13.0,
                        1,
                        1,
                        c(0x34D399, 1.0),
                    );

                    if state.mode == WizardMode::Install {
                        let open_rc = D2D_RECT_F { left: cx - 156.0, top: 282.0, right: cx + 28.0, bottom: 324.0 };
                        let done_rc = D2D_RECT_F { left: cx + 38.0, top: 282.0, right: cx + 156.0, bottom: 324.0 };
                        state.hits.push((open_rc, HitId::PrimaryAction));
                        state.hits.push((done_rc, HitId::DoneClose));
                        self.draw_cta_button(open_rc, "Open Control Center", false, false, state.hovered == Some(HitId::PrimaryAction));
                        self.draw_cta_button(done_rc, "Done", false, true, state.hovered == Some(HitId::DoneClose));
                    } else {
                        let done_rc = D2D_RECT_F { left: cx - 96.0, top: 282.0, right: cx + 96.0, bottom: 324.0 };
                        state.hits.push((done_rc, HitId::DoneClose));
                        self.draw_cta_button(done_rc, "Done", false, false, state.hovered == Some(HitId::DoneClose));
                    }
                }
                WizardStage::Failed => {
                    self.draw_text(
                        "Segoe UI Variable Text",
                        state.error_text.as_deref().unwrap_or("Operation failed."),
                        D2D_RECT_F { left: 42.0, top: 228.0, right: WIN_W - 42.0, bottom: 274.0 },
                        12.5,
                        1,
                        1,
                        c(0xFCA5A5, 1.0),
                    );
                    let close_rc = D2D_RECT_F { left: cx - 96.0, top: 286.0, right: cx + 96.0, bottom: 326.0 };
                    state.hits.push((close_rc, HitId::DoneClose));
                    self.draw_cta_button(close_rc, "Close", true, false, state.hovered == Some(HitId::DoneClose));
                }
            }

            // Quiet studio footer
            self.draw_text(
                "Segoe UI Variable Text",
                &format!("Lumora Island is lifetime free  ·  Built exclusively by {}.", STUDIO_NAME),
                D2D_RECT_F { left: 24.0, top: h - 34.0, right: WIN_W - 24.0, bottom: h - 12.0 },
                11.2,
                0,
                1,
                c(0x64748B, 0.95),
            );

            // Subtle outer rim hairline
            if let Ok(frame_bd) = self.rt.CreateSolidColorBrush(&c(0x38BDF8, 0.22), None) {
                self.rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: 0.75, top: 0.75, right: WIN_W - 0.75, bottom: h - 0.75 },
                        radiusX: 12.0,
                        radiusY: 12.0,
                    },
                    &frame_bd,
                    1.0,
                    None,
                );
            }

            let _ = self.rt.EndDraw(None, None);
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let _ = BitBlt(hdc, 0, 0, pix_w, pix_h, self.mem_dc, 0, 0, SRCCOPY);
            }
            let _ = EndPaint(hwnd, &ps);
        }
    }
}

impl Drop for SetupUi {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_invalid() {
                let _ = DeleteObject(self.dib);
            }
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

struct AppCtx {
    state: Arc<Mutex<WizardState>>,
    ui: SetupUi,
}

fn sync_window_height(hwnd: HWND, ui: &mut SetupUi, target_h: f32) {
    unsafe {
        let sw = (WIN_W * ui.dpi_scale).round() as i32;
        let sh = (target_h * ui.dpi_scale).round() as i32;
        let _ = SetWindowPos(hwnd, None, 0, 0, sw, sh, SWP_NOMOVE | SWP_NOZORDER);
        ui.resize_target(hwnd);
    }
}

unsafe extern "system" fn setup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
        as *mut AppCtx;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ctx = &mut *ptr;

    match msg {
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            let x_dip = pt.x as f32 / ctx.ui.dpi_scale;
            let y_dip = pt.y as f32 / ctx.ui.dpi_scale;
            if y_dip < 38.0 && x_dip < WIN_W - 84.0 {
                return LRESULT(HTCAPTION as isize);
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let mut st = ctx.state.lock().unwrap();
            let hov = st
                .hits
                .iter()
                .find(|(rc, _)| x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom)
                .map(|(_, id)| *id);
            if st.hovered != hov {
                st.hovered = hov;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let clicked = {
                let st = ctx.state.lock().unwrap();
                st.hits
                    .iter()
                    .find(|(rc, _)| x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom)
                    .map(|(_, id)| *id)
            };
            if let Some(id) = clicked {
                handle_click(hwnd, &mut ctx.ui, &ctx.state, id);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let (running, should_close) = {
                let st = ctx.state.lock().unwrap();
                (
                    st.stage == WizardStage::Running,
                    st.auto_close_at.is_some_and(|t| Instant::now() >= t),
                )
            };
            if should_close {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if running {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut st = ctx.state.lock().unwrap();
            ctx.ui.render(hwnd, &mut st);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_click(hwnd: HWND, ui: &mut SetupUi, state_arc: &Arc<Mutex<WizardState>>, id: HitId) {
    let mut st = state_arc.lock().unwrap();
    match id {
        HitId::Minimize => unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        },
        HitId::Close | HitId::DoneClose => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        HitId::ToggleOptions => {
            st.options_open = !st.options_open;
            let target_h = if !st.options_open {
                WIN_H_BASE
            } else if st.mode == WizardMode::Install {
                WIN_H_INSTALL_OPTS
            } else {
                WIN_H_UNINSTALL_OPTS
            };
            st.cur_height = target_h;
            drop(st);
            sync_window_height(hwnd, ui, target_h);
        }
        HitId::BrowseFolder => {
            let cur = st.install_opts.install_dir.clone();
            drop(st);
            if let Some(chosen) = pick_install_folder(&cur) {
                let mut s = state_arc.lock().unwrap();
                s.available_label = format_bytes(available_disk_bytes(&chosen));
                s.install_opts.install_dir = chosen;
            }
        }
        HitId::CheckDesktop => st.install_opts.desktop_shortcut = !st.install_opts.desktop_shortcut,
        HitId::CheckStartMenu => st.install_opts.start_menu = !st.install_opts.start_menu,
        HitId::CheckStartup => {
            st.install_opts.launch_at_startup = !st.install_opts.launch_at_startup
        }
        HitId::CheckStartNow => st.install_opts.start_now = !st.install_opts.start_now,
        HitId::CheckRemoveData => st.remove_user_data = !st.remove_user_data,
        HitId::PrimaryAction => match (st.mode, st.stage) {
            (WizardMode::Install, WizardStage::Ready) => {
                st.stage = WizardStage::Running;
                st.options_open = false;
                st.cur_height = WIN_H_BASE;
                st.progress = 0.08;
                st.phase = if st.is_update {
                    format!("Updating Lumora Island to {}", PRODUCT_VERSION)
                } else {
                    "Preparing Setup...".to_string()
                };
                st.detail = "Checking installation environment...".to_string();
                let opts = st.install_opts.clone();
                let auto_u = st.auto_update;
                let relaunch = st.relaunch_after;
                drop(st);
                sync_window_height(hwnd, ui, WIN_H_BASE);
                spawn_install_worker(hwnd, state_arc, opts, auto_u, relaunch);
                return;
            }
            (WizardMode::Uninstall, WizardStage::Ready) => {
                st.stage = WizardStage::Running;
                st.options_open = false;
                st.cur_height = WIN_H_BASE;
                st.progress = 0.08;
                st.phase = "Preparing Removal...".to_string();
                st.detail = "Stopping active Lumora Island instances...".to_string();
                let rm_data = st.remove_user_data;
                drop(st);
                sync_window_height(hwnd, ui, WIN_H_BASE);
                let cloned = Arc::clone(state_arc);
                let hwnd_raw = hwnd.0 as isize;
                std::thread::spawn(move || {
                    let res = perform_uninstall(rm_data, |p, phase, detail| {
                        let mut s = cloned.lock().unwrap();
                        s.progress = p;
                        s.phase = phase.to_string();
                        s.detail = detail.to_string();
                        unsafe {
                            let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
                        }
                    });
                    let mut s = cloned.lock().unwrap();
                    match res {
                        Ok(_) => {
                            s.stage = WizardStage::Done;
                            s.progress = 1.0;
                        }
                        Err(e) => {
                            s.stage = WizardStage::Failed;
                            s.error_text = Some(e);
                        }
                    }
                    unsafe {
                        let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
                    }
                });
                return;
            }
            (WizardMode::Install, WizardStage::Done) => {
                let ctrl = PathBuf::from(&st.install_opts.install_dir).join("lumora-control.exe");
                if ctrl.exists() {
                    let _ = std::process::Command::new(ctrl).spawn();
                }
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            _ => {}
        },
    }
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

fn spawn_install_worker(
    hwnd: HWND,
    state_arc: &Arc<Mutex<WizardState>>,
    opts: InstallOptions,
    auto_update: bool,
    relaunch_after: bool,
) {
    let cloned = Arc::clone(state_arc);
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let res = perform_install(&opts, |p, phase, detail| {
            let mut s = cloned.lock().unwrap();
            s.progress = p;
            s.phase = phase.to_string();
            s.detail = detail.to_string();
            unsafe {
                let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
            }
        });
        let mut s = cloned.lock().unwrap();
        match res {
            Ok(install_dir) => {
                if relaunch_after {
                    let ctrl = install_dir.join("lumora-control.exe");
                    if ctrl.exists() {
                        let _ = std::process::Command::new(ctrl).spawn();
                    }
                }
                s.stage = WizardStage::Done;
                s.progress = 1.0;
                if auto_update {
                    s.auto_close_at =
                        Some(Instant::now() + std::time::Duration::from_millis(900));
                }
            }
            Err(e) => {
                s.stage = WizardStage::Failed;
                s.error_text = Some(e);
            }
        }
        unsafe {
            let _ = InvalidateRect(HWND(hwnd_raw as *mut _), None, false);
        }
    });
}

fn detect_mode() -> WizardMode {
    if std::env::args().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        return WizardMode::Uninstall;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
            if name.to_ascii_lowercase().contains("uninstall") {
                return WizardMode::Uninstall;
            }
        }
    }
    WizardMode::Install
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let mode = detect_mode();
        let auto_update =
            mode == WizardMode::Install && std::env::args().any(|a| a.eq_ignore_ascii_case("--auto-update"));
        let relaunch_after = std::env::args().any(|a| a.eq_ignore_ascii_case("--relaunch"));
        let class_name = wide("LumoraIslandSetupWindow");
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(setup_wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let scr_w = GetSystemMetrics(SM_CXSCREEN);
        let scr_h = GetSystemMetrics(SM_CYSCREEN);
        let title = wide(if mode == WizardMode::Uninstall {
            "Lumora Island Uninstaller"
        } else if auto_update {
            "Lumora Island Updater"
        } else {
            "Lumora Island Setup"
        });

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            (scr_w - WIN_W as i32) / 2,
            (scr_h - WIN_H_BASE as i32) / 2,
            WIN_W as i32,
            WIN_H_BASE as i32,
            None,
            None,
            hinst,
            None,
        )
        .expect("Failed creating Lumora Setup window");

        let dark: i32 = 1;
        let round: u32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&round as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        if let Ok(hicon) =
            CreateIconFromResourceEx(ICON_PNG, true, 0x0003_0000, 128, 128, LR_DEFAULTCOLOR)
        {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(hicon.0 as isize));
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(hicon.0 as isize));
        }

        let ui = SetupUi::new(hwnd).expect("Failed initializing Direct2D Setup UI");
        let scaled_w = (WIN_W * ui.dpi_scale).round() as i32;
        let scaled_h = (WIN_H_BASE * ui.dpi_scale).round() as i32;
        let _ = SetWindowPos(
            hwnd,
            None,
            (scr_w - scaled_w) / 2,
            (scr_h - scaled_h) / 2,
            scaled_w,
            scaled_h,
            SWP_NOZORDER,
        );

        let mut opts = InstallOptions::default();
        if mode == WizardMode::Uninstall {
            opts.install_dir = active_uninstall_dir().to_string_lossy().to_string();
        } else {
            opts.install_dir = default_install_dir().to_string_lossy().to_string();
        }
        let avail = format_bytes(available_disk_bytes(&opts.install_dir));
        let req = format_bytes(estimated_required_bytes());

        let state = Arc::new(Mutex::new(WizardState {
            mode,
            stage: if auto_update { WizardStage::Running } else { WizardStage::Ready },
            is_update: is_already_installed() || auto_update,
            auto_update,
            relaunch_after,
            auto_close_at: None,
            options_open: false,
            cur_height: WIN_H_BASE,
            install_opts: opts.clone(),
            remove_user_data: false,
            required_label: req,
            available_label: avail,
            progress: if auto_update { 0.08 } else { 0.0 },
            phase: if auto_update {
                format!("Updating Lumora Island to {}", PRODUCT_VERSION)
            } else {
                String::new()
            },
            detail: if auto_update {
                "Preserving local data and preparing updated binaries...".to_string()
            } else {
                String::new()
            },
            error_text: None,
            hovered: None,
            hits: Vec::new(),
            started_at: Instant::now(),
        }));

        let ctx = Box::new(AppCtx {
            state: Arc::clone(&state),
            ui,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);

        let _ = SetTimer(hwnd, 1, 33, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        if auto_update {
            spawn_install_worker(hwnd, &state, opts, true, relaunch_after);
        }

        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    CoUninitialize();
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }
}
