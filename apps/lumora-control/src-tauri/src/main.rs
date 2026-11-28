#![windows_subsystem = "windows"]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::{Arc, Mutex};

use lumora_core::{
    AccentMode, AnimationStyle, BackdropMaterial, ClockFormat, ContourBorderMode, LICENSE_SUMMARY,
    PRODUCT_TAGLINE, PRODUCT_VERSION, Position, ProgressStyle, RgbaColor, STUDIO_NAME,
    STUDIO_TAGLINE, STUDIO_TEAM_SUMMARY, Settings, ShapeStyle, SpectrumStyle, THEME_PALETTES, ipc,
    storage,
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
    D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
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
    LR_DEFAULTCOLOR, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW,
    SM_CXSCREEN, SM_CYSCREEN, SW_MINIMIZE, SW_SHOW, SWP_NOACTIVATE, SendMessageW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, WM_DESTROY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_SETICON, WM_TIMER,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_POPUP,
};

const ICON_PNG: &[u8] = include_bytes!("../../../../assets/brand/lumora-icon-128.png");
const BANNER_PNG: &[u8] = include_bytes!("../../../../assets/brand/lumora-banner.png");

const WIN_W: f32 = 1000.0;
const WIN_H: f32 = 680.0;
const SIDE_W: f32 = 232.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Overview = 0,
    Geometry = 1,
    Themes = 2,
    Motion = 3,
    Modules = 4,
    About = 5,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    Minimize,
    Close,
    SelectTab(NavTab),
    ToggleNotchVisibility,
    RestartOverlay,
    ResetDefaults,
    ToggleBool(&'static str),
    SetShape(ShapeStyle),
    SetPosition(Position),
    SetMonitor(i32),
    SetBorderMode(ContourBorderMode),
    SetAccentMode(AccentMode),
    SetBackdrop(BackdropMaterial),
    SetAnimStyle(AnimationStyle),
    SetFps(u32),
    SetProgressStyle(ProgressStyle),
    SetSpectrumStyle(SpectrumStyle),
    SetClockFormat(ClockFormat),
    SetHotkeyMod(&'static str),
    SelectTheme(usize),
    Slider(&'static str, f32, f32),
}

struct HitBox {
    rect: D2D_RECT_F,
    action: Action,
}

struct ControlState {
    tab: NavTab,
    scroll_y: f32,
    max_scroll: f32,
    settings: Settings,
    overlay_online: bool,
    portable: bool,
    settings_path: String,
    hovered_idx: Option<usize>,
    dragging_slider: Option<(D2D_RECT_F, &'static str, f32, f32)>,
    hits: Vec<HitBox>,
}

struct ControlUi {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: ID2D1RenderTarget,
    dc_rt: ID2D1DCRenderTarget,
    mem_dc: HDC,
    dib: HBITMAP,
    dib_w: i32,
    dib_h: i32,
    _round_stroke: Option<ID2D1StrokeStyle>,
    icon_bmp: Option<ID2D1Bitmap>,
    banner_bmp: Option<ID2D1Bitmap>,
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

fn rgba_to_d2d(col: RgbaColor, alpha_mul: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: col.r,
        g: col.g,
        b: col.b,
        a: (col.a * alpha_mul).clamp(0.0, 1.0),
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn decode_png(rt: &ID2D1RenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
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

impl ControlUi {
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
            let icon_bmp = decode_png(&rt, ICON_PNG);
            let banner_bmp = decode_png(&rt, BANNER_PNG);

            Ok(Self {
                d2d,
                dwrite,
                rt,
                dc_rt,
                mem_dc,
                dib: HBITMAP::default(),
                dib_w: 0,
                dib_h: 0,
                _round_stroke: round_stroke,
                icon_bmp,
                banner_bmp,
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

    unsafe fn fill_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, col: D2D1_COLOR_F) {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: col },
            D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { a: 0.0, ..col } },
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

    unsafe fn draw_card(&self, rect: D2D_RECT_F, title: &str) {
        if let (Ok(bg), Ok(bd)) = (
            self.rt.CreateSolidColorBrush(&c(0x101726, 0.92), None),
            self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.14), None),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect, radiusX: 14.0, radiusY: 14.0 };
            self.rt.FillRoundedRectangle(&rr, &bg);
            self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        }
        if !title.is_empty() {
            self.draw_text(
                "Bahnschrift",
                title,
                D2D_RECT_F {
                    left: rect.left + 18.0,
                    top: rect.top + 12.0,
                    right: rect.right - 18.0,
                    bottom: rect.top + 34.0,
                },
                13.5,
                2,
                0,
                c(0xF1F5F9, 1.0),
            );
        }
    }

    unsafe fn draw_btn(&self, rect: D2D_RECT_F, label: &str, primary: bool, hovered: bool) {
        let rr = D2D1_ROUNDED_RECT { rect, radiusX: 9.0, radiusY: 9.0 };
        let (bg, bd) = if primary {
            (if hovered { 0x2563EB } else { 0x1D63FF }, 0x22D3EE)
        } else {
            (if hovered { 0x1A2640 } else { 0x11192B }, 0x334155)
        };
        if let (Ok(b_br), Ok(bd_br)) = (
            self.rt.CreateSolidColorBrush(&c(bg, 1.0), None),
            self.rt.CreateSolidColorBrush(&c(bd, if primary { 0.65 } else { 0.6 }), None),
        ) {
            self.rt.FillRoundedRectangle(&rr, &b_br);
            self.rt.DrawRoundedRectangle(&rr, &bd_br, 1.0, None);
        }
        self.draw_text("Segoe UI Variable Text", label, rect, 12.0, 1, 1, c(0xF1F5F9, 1.0));
    }

    unsafe fn draw_toggle(
        &self,
        hits: &mut Vec<HitBox>,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        hint: &str,
        on: bool,
        key: &'static str,
    ) {
        let row_rc = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + 44.0 };
        self.draw_text(
            "Segoe UI Variable Text",
            title,
            D2D_RECT_F { left: x, top: y + 2.0, right: x + w - 60.0, bottom: y + 22.0 },
            12.8,
            1,
            0,
            c(0xF1F5F9, 1.0),
        );
        self.draw_text(
            "Segoe UI Variable Text",
            hint,
            D2D_RECT_F { left: x, top: y + 22.0, right: x + w - 60.0, bottom: y + 40.0 },
            11.0,
            0,
            0,
            c(0x64748B, 1.0),
        );

        let sw_rc = D2D_RECT_F { left: x + w - 46.0, top: y + 10.0, right: x + w, bottom: y + 34.0 };
        hits.push(HitBox { rect: row_rc, action: Action::ToggleBool(key) });

        if let (Ok(bg), Ok(bd), Ok(knob)) = (
            self.rt.CreateSolidColorBrush(&c(if on { 0x1D63FF } else { 0x070B13 }, if on { 0.38 } else { 1.0 }), None),
            self.rt.CreateSolidColorBrush(&c(if on { 0x22D3EE } else { 0x334155 }, 0.9), None),
            self.rt.CreateSolidColorBrush(&c(if on { 0x22D3EE } else { 0x94A3B8 }, 1.0), None),
        ) {
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: sw_rc, radiusX: 7.0, radiusY: 7.0 }, &bg);
            self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: sw_rc, radiusX: 7.0, radiusY: 7.0 }, &bd, 1.0, None);
            let kx = if on { sw_rc.right - 20.0 } else { sw_rc.left + 4.0 };
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: kx, top: sw_rc.top + 4.0, right: kx + 16.0, bottom: sw_rc.bottom - 4.0 },
                    radiusX: 5.0,
                    radiusY: 5.0,
                },
                &knob,
            );
        }
    }

    unsafe fn draw_slider(
        &self,
        hits: &mut Vec<HitBox>,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        val_label: &str,
        val: f32,
        min: f32,
        max: f32,
        key: &'static str,
    ) {
        self.draw_text(
            "Segoe UI Variable Text",
            title,
            D2D_RECT_F { left: x, top: y, right: x + w - 90.0, bottom: y + 20.0 },
            12.5,
            1,
            0,
            c(0xF1F5F9, 1.0),
        );
        self.draw_text(
            "Consolas",
            val_label,
            D2D_RECT_F { left: x + w - 86.0, top: y, right: x + w, bottom: y + 20.0 },
            11.5,
            1,
            2,
            c(0x22D3EE, 1.0),
        );

        let track = D2D_RECT_F { left: x, top: y + 26.0, right: x + w, bottom: y + 32.0 };
        let hit_rc = D2D_RECT_F { left: x - 4.0, top: y + 18.0, right: x + w + 4.0, bottom: y + 40.0 };
        hits.push(HitBox { rect: hit_rc, action: Action::Slider(key, min, max) });

        let ratio = ((val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        if let (Ok(t_br), Ok(f_br), Ok(k_br)) = (
            self.rt.CreateSolidColorBrush(&c(0x060911, 1.0), None),
            self.rt.CreateSolidColorBrush(&c(0x22D3EE, 1.0), None),
            self.rt.CreateSolidColorBrush(&c(0xF1F5F9, 1.0), None),
        ) {
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: track, radiusX: 3.0, radiusY: 3.0 }, &t_br);
            let fw = (w * ratio).max(4.0);
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: D2D_RECT_F { right: x + fw, ..track }, radiusX: 3.0, radiusY: 3.0 },
                &f_br,
            );
            let kx = x + w * ratio;
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: kx - 6.0, top: y + 22.0, right: kx + 6.0, bottom: y + 36.0 },
                    radiusX: 4.0,
                    radiusY: 4.0,
                },
                &k_br,
            );
        }
    }

    unsafe fn draw_chip_group(
        &self,
        hits: &mut Vec<HitBox>,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        items: &[(&str, bool, Action)],
    ) {
        self.draw_text(
            "Segoe UI Variable Text",
            title,
            D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + 20.0 },
            12.5,
            1,
            0,
            c(0xF1F5F9, 1.0),
        );
        let gap = 8.0;
        let cw = (w - gap * (items.len().saturating_sub(1) as f32)) / items.len().max(1) as f32;
        for (i, (lbl, active, act)) in items.iter().enumerate() {
            let cx0 = x + (i as f32) * (cw + gap);
            let rc = D2D_RECT_F { left: cx0, top: y + 24.0, right: cx0 + cw, bottom: y + 54.0 };
            hits.push(HitBox { rect: rc, action: *act });
            if let (Ok(bg), Ok(bd)) = (
                self.rt.CreateSolidColorBrush(&c(if *active { 0x1D63FF } else { 0x070B13 }, if *active { 0.28 } else { 1.0 }), None),
                self.rt.CreateSolidColorBrush(&c(if *active { 0x22D3EE } else { 0x334155 }, 0.8), None),
            ) {
                let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 8.0, radiusY: 8.0 };
                self.rt.FillRoundedRectangle(&rr, &bg);
                self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
            }
            self.draw_text(
                "Segoe UI Variable Text",
                lbl,
                rc,
                11.5,
                if *active { 2 } else { 1 },
                1,
                c(if *active { 0xF1F5F9 } else { 0x94A3B8 }, 1.0),
            );
        }
    }

    unsafe fn draw_preview_stage(&self, x: f32, y: f32, w: f32, settings: &Settings) {
        let stage = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + 124.0 };
        if let (Ok(bg), Ok(bd), Ok(bezel)) = (
            self.rt.CreateSolidColorBrush(&c(0x070B14, 1.0), None),
            self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.16), None),
            self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.25), None),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect: stage, radiusX: 16.0, radiusY: 16.0 };
            self.rt.FillRoundedRectangle(&rr, &bg);
            self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
            self.rt.FillRectangle(
                &D2D_RECT_F { left: x + 2.0, top: y + 1.0, right: x + w - 2.0, bottom: y + 3.5 },
                &bezel,
            );
        }

        let colors = settings.resolved_colors();
        let pw = 248.0;
        let ph = 38.0;
        let px = x + (w - pw) * 0.5;
        let is_notch = settings.shape_style == ShapeStyle::Notch && !settings.position.is_bottom();
        let py = if is_notch { y + 2.0 } else { y + 14.0 };
        let radius = match settings.shape_style {
            ShapeStyle::Notch => 16.0,
            ShapeStyle::Pill => 19.0,
            ShapeStyle::Win11 => 11.0,
        };
        let p_rc = D2D_RECT_F { left: px, top: py, right: px + pw, bottom: py + ph };
        let alpha = if settings.enabled { settings.pill_opacity } else { 0.35 };

        if let Ok(pbg) = self.rt.CreateSolidColorBrush(&rgba_to_d2d(colors.bg, alpha), None) {
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        top: if is_notch { py - radius } else { py },
                        ..p_rc
                    },
                    radiusX: radius,
                    radiusY: radius,
                },
                &pbg,
            );
        }
        if settings.contour_border_mode != ContourBorderMode::Borderless {
            let bcol = if settings.contour_border_mode == ContourBorderMode::Auto {
                colors.accent
            } else {
                colors.border
            };
            if let Ok(pbd) = self.rt.CreateSolidColorBrush(&rgba_to_d2d(bcol, alpha), None) {
                self.rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: p_rc, radiusX: radius, radiusY: radius },
                    &pbd,
                    1.2,
                    None,
                );
            }
        }
        if let Ok(dot) = self.rt.CreateSolidColorBrush(&rgba_to_d2d(colors.accent, alpha), None) {
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: px + 14.0, top: py + 15.0, right: px + 22.0, bottom: py + 23.0 },
                    radiusX: 2.0,
                    radiusY: 2.0,
                },
                &dot,
            );
        }
        self.draw_text(
            "Bahnschrift",
            "LUMORA",
            D2D_RECT_F { left: px + 28.0, top: py, right: px + 140.0, bottom: py + ph },
            12.0,
            2,
            0,
            rgba_to_d2d(colors.fg, alpha),
        );
        self.draw_text(
            "Segoe UI Variable Text",
            "09:41 AM",
            D2D_RECT_F { left: px + 130.0, top: py, right: px + pw - 14.0, bottom: py + ph },
            11.5,
            1,
            2,
            rgba_to_d2d(colors.secondary, alpha),
        );

        let shape_name = match settings.shape_style {
            ShapeStyle::Notch => "NOTCH",
            ShapeStyle::Pill => "PILL",
            ShapeStyle::Win11 => "WIN11",
        };
        let cap = format!("Live Silhouette Preview  |  {}  |  {}", shape_name, settings.theme_preset);
        self.draw_text(
            "Segoe UI Variable Text",
            &cap,
            D2D_RECT_F { left: x, top: y + 92.0, right: x + w, bottom: y + 116.0 },
            11.5,
            0,
            1,
            c(0x94A3B8, 1.0),
        );
    }

    fn render(&mut self, hwnd: HWND, st: &mut ControlState) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let pix_w = (rc.right - rc.left).max(1);
        let pix_h = (rc.bottom - rc.top).max(1);
        if !self.ensure_surface(pix_w, pix_h) {
            return;
        }
        st.hits.clear();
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

            self.rt.Clear(Some(&c(0x05070B, 1.0)));
            self.fill_glow(WIN_W - 80.0, 20.0, 420.0, 240.0, c(0x1D63FF, 0.14));
            self.fill_glow(SIDE_W + 90.0, WIN_H, 320.0, 200.0, c(0x22D3EE, 0.08));

            // Sidebar
            if let (Ok(sbg), Ok(line_br)) = (
                self.rt.CreateSolidColorBrush(&c(0x0B101B, 0.96), None),
                self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.14), None),
            ) {
                self.rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: SIDE_W, bottom: WIN_H }, &sbg);
                self.rt.DrawLine(D2D_POINT_2F { x: SIDE_W, y: 0.0 }, D2D_POINT_2F { x: SIDE_W, y: WIN_H }, &line_br, 1.0, None);
                self.rt.DrawLine(D2D_POINT_2F { x: 16.0, y: 78.0 }, D2D_POINT_2F { x: SIDE_W - 16.0, y: 78.0 }, &line_br, 1.0, None);
                self.rt.DrawLine(D2D_POINT_2F { x: 16.0, y: WIN_H - 68.0 }, D2D_POINT_2F { x: SIDE_W - 16.0, y: WIN_H - 68.0 }, &line_br, 1.0, None);
            }

            if let Some(ref icon) = self.icon_bmp {
                self.rt.DrawBitmap(
                    icon,
                    Some(&D2D_RECT_F { left: 20.0, top: 22.0, right: 58.0, bottom: 60.0 }),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            self.draw_text("Bahnschrift", "LUMORA ISLAND", D2D_RECT_F { left: 66.0, top: 21.0, right: SIDE_W - 10.0, bottom: 40.0 }, 13.5, 2, 0, c(0xF1F5F9, 1.0));
            self.draw_text("Segoe UI Variable Text", PRODUCT_TAGLINE, D2D_RECT_F { left: 66.0, top: 41.0, right: SIDE_W - 10.0, bottom: 58.0 }, 10.2, 1, 0, c(0x22D3EE, 0.95));

            let tabs = [
                (NavTab::Overview, "Overview"),
                (NavTab::Geometry, "Position & Shape"),
                (NavTab::Themes, "Themes & Material"),
                (NavTab::Motion, "Motion & Audio"),
                (NavTab::Modules, "Modules & Hotkeys"),
                (NavTab::About, "About"),
            ];
            for (idx, (t, lbl)) in tabs.iter().enumerate() {
                let y = 94.0 + (idx as f32) * 42.0;
                let rc = D2D_RECT_F { left: 14.0, top: y, right: SIDE_W - 14.0, bottom: y + 36.0 };
                let active = st.tab == *t;
                st.hits.push(HitBox { rect: rc, action: Action::SelectTab(*t) });
                if active {
                    if let (Ok(bg), Ok(bd), Ok(dot)) = (
                        self.rt.CreateSolidColorBrush(&c(0x1D63FF, 0.2), None),
                        self.rt.CreateSolidColorBrush(&c(0x22D3EE, 0.35), None),
                        self.rt.CreateSolidColorBrush(&c(0x22D3EE, 1.0), None),
                    ) {
                        let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 10.0, radiusY: 10.0 };
                        self.rt.FillRoundedRectangle(&rr, &bg);
                        self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
                        self.rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F { left: rc.right - 14.0, top: y + 15.0, right: rc.right - 8.0, bottom: y + 21.0 },
                                radiusX: 2.0,
                                radiusY: 2.0,
                            },
                            &dot,
                        );
                    }
                }
                self.draw_text(
                    "Segoe UI Variable Text",
                    lbl,
                    D2D_RECT_F { left: 26.0, top: y, right: SIDE_W - 26.0, bottom: y + 36.0 },
                    13.0,
                    if active { 2 } else { 1 },
                    0,
                    c(if active { 0xF1F5F9 } else { 0x94A3B8 }, 1.0),
                );
            }

            // Sidebar Status Box
            let sb_rc = D2D_RECT_F { left: 16.0, top: WIN_H - 54.0, right: SIDE_W - 16.0, bottom: WIN_H - 16.0 };
            if let (Ok(bg), Ok(bd), Ok(led)) = (
                self.rt.CreateSolidColorBrush(&c(0x101726, 1.0), None),
                self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.14), None),
                self.rt.CreateSolidColorBrush(&c(if st.overlay_online { 0x22C55E } else { 0x64748B }, 1.0), None),
            ) {
                let rr = D2D1_ROUNDED_RECT { rect: sb_rc, radiusX: 10.0, radiusY: 10.0 };
                self.rt.FillRoundedRectangle(&rr, &bg);
                self.rt.DrawRoundedRectangle(&rr, &bd, 1.0, None);
                self.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: sb_rc.left + 12.0, top: sb_rc.top + 15.0, right: sb_rc.left + 20.0, bottom: sb_rc.top + 23.0 },
                        radiusX: 3.0,
                        radiusY: 3.0,
                    },
                    &led,
                );
            }
            self.draw_text(
                "Segoe UI Variable Text",
                if st.overlay_online { "Notch Active" } else { "Notch Standby" },
                D2D_RECT_F { left: sb_rc.left + 28.0, top: sb_rc.top, right: sb_rc.right - 46.0, bottom: sb_rc.bottom },
                12.0,
                1,
                0,
                c(0xCBD5E1, 1.0),
            );
            self.draw_text(
                "Consolas",
                &format!("v{}", PRODUCT_VERSION),
                D2D_RECT_F { left: sb_rc.right - 48.0, top: sb_rc.top, right: sb_rc.right - 10.0, bottom: sb_rc.bottom },
                11.0,
                0,
                2,
                c(0x64748B, 1.0),
            );

            // Topbar
            let (page_title, page_desc) = match st.tab {
                NavTab::Overview => ("LUMORA ISLAND", PRODUCT_TAGLINE),
                NavTab::Geometry => ("Position & Shape", "Screen anchor, target monitor, offsets, and silhouette"),
                NavTab::Themes => ("Themes & Material", "Lumora curated palettes, opacity, bloom, and backdrop"),
                NavTab::Motion => ("Motion & Audio", "Spring physics, refresh pacing, and spectrum visualizers"),
                NavTab::Modules => ("Modules & Hotkeys", "System monitors, privacy dots, and global hotkeys"),
                NavTab::About => ("About Lumora Island", PRODUCT_TAGLINE),
            };
            self.draw_text("Bahnschrift", page_title, D2D_RECT_F { left: SIDE_W + 28.0, top: 16.0, right: WIN_W - 230.0, bottom: 42.0 }, 20.0, 2, 0, c(0xF1F5F9, 1.0));
            self.draw_text("Segoe UI Variable Text", page_desc, D2D_RECT_F { left: SIDE_W + 28.0, top: 42.0, right: WIN_W - 230.0, bottom: 62.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));

            let tog_rc = D2D_RECT_F { left: WIN_W - 216.0, top: 20.0, right: WIN_W - 102.0, bottom: 52.0 };
            let min_rc = D2D_RECT_F { left: WIN_W - 88.0, top: 20.0, right: WIN_W - 58.0, bottom: 52.0 };
            let cls_rc = D2D_RECT_F { left: WIN_W - 50.0, top: 20.0, right: WIN_W - 20.0, bottom: 52.0 };

            let h_tog = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: tog_rc, action: Action::ToggleNotchVisibility });
            self.draw_btn(tog_rc, "Toggle Notch", false, h_tog);

            let h_min = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: min_rc, action: Action::Minimize });
            self.draw_btn(min_rc, "-", false, h_min);

            let h_cls = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: cls_rc, action: Action::Close });
            self.draw_btn(cls_rc, "X", false, h_cls);

            if let Ok(line_br) = self.rt.CreateSolidColorBrush(&c(0x94A3B8, 0.14), None) {
                self.rt.DrawLine(D2D_POINT_2F { x: SIDE_W, y: 74.0 }, D2D_POINT_2F { x: WIN_W, y: 74.0 }, &line_br, 1.0, None);
            }

            // Scrollable body
            let body_clip = D2D_RECT_F { left: SIDE_W + 1.0, top: 75.0, right: WIN_W, bottom: WIN_H };
            self.rt.PushAxisAlignedClip(&body_clip, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            let cx = SIDE_W + 28.0;
            let cw = WIN_W - SIDE_W - 56.0;
            let mut y = 92.0 - st.scroll_y;
            let s = &st.settings;

            match st.tab {
                NavTab::Overview => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    let card_l = D2D_RECT_F { left: cx, top: y, right: cx + cw * 0.49, bottom: y + 196.0 };
                    let card_r = D2D_RECT_F { left: cx + cw * 0.51, top: y, right: cx + cw, bottom: y + 196.0 };
                    self.draw_card(card_l, "Island Engine");
                    let lw = card_l.right - card_l.left - 36.0;
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 42.0, lw, "Enable Lumora Island", "Display floating notch on screen", s.enabled, "enabled");
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 92.0, lw, "Launch at Sign-In", "Start automatically with Windows", s.launch_at_startup, "launch_at_startup");
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 142.0, lw, "Auto-Hide Fullscreen", "Hide during fullscreen games & video", s.auto_hide_fullscreen, "auto_hide_fullscreen");

                    self.draw_card(card_r, "Runtime & Actions");
                    self.draw_text("Segoe UI Variable Text", if st.portable { "Mode: Standalone Portable" } else { "Mode: Installed Desktop" }, D2D_RECT_F { left: card_r.left + 18.0, top: y + 44.0, right: card_r.right - 18.0, bottom: y + 68.0 }, 12.5, 1, 0, c(0x22D3EE, 1.0));
                    let r_btn = D2D_RECT_F { left: card_r.left + 18.0, top: y + 84.0, right: card_r.right - 18.0, bottom: y + 120.0 };
                    let h1 = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: r_btn, action: Action::RestartOverlay });
                    self.draw_btn(r_btn, "Restart Notch Engine", true, h1);

                    let d_btn = D2D_RECT_F { left: card_r.left + 18.0, top: y + 132.0, right: card_r.right - 18.0, bottom: y + 168.0 };
                    let h2 = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: d_btn, action: Action::ResetDefaults });
                    self.draw_btn(d_btn, "Reset Factory Defaults", false, h2);
                    y += 212.0;
                }
                NavTab::Geometry => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 250.0 };
                    self.draw_card(c1, "Silhouette & Display Anchor");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Island Shape", &[
                        ("Top-Edge Notch", s.shape_style == ShapeStyle::Notch, Action::SetShape(ShapeStyle::Notch)),
                        ("Floating Pill", s.shape_style == ShapeStyle::Pill, Action::SetShape(ShapeStyle::Pill)),
                        ("Windows 11 Card", s.shape_style == ShapeStyle::Win11, Action::SetShape(ShapeStyle::Win11)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 112.0, cw - 36.0, "Top Anchor", &[
                        ("Top Left", s.position == Position::TopLeft, Action::SetPosition(Position::TopLeft)),
                        ("Top Center", s.position == Position::TopCenter, Action::SetPosition(Position::TopCenter)),
                        ("Top Right", s.position == Position::TopRight, Action::SetPosition(Position::TopRight)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 174.0, cw - 36.0, "Bottom Anchor", &[
                        ("Bottom Left", s.position == Position::BottomLeft, Action::SetPosition(Position::BottomLeft)),
                        ("Bottom Center", s.position == Position::BottomCenter, Action::SetPosition(Position::BottomCenter)),
                        ("Bottom Right", s.position == Position::BottomRight, Action::SetPosition(Position::BottomRight)),
                    ]);
                    y += 264.0;

                    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 318.0 };
                    self.draw_card(c2, "Monitor, Offsets & Border");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Target Monitor", &[
                        ("Primary", s.target_monitor == 0, Action::SetMonitor(0)),
                        ("Follow Cursor", s.target_monitor == -1, Action::SetMonitor(-1)),
                        ("Display 1", s.target_monitor == 1, Action::SetMonitor(1)),
                        ("Display 2", s.target_monitor == 2, Action::SetMonitor(2)),
                    ]);
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 114.0, cw - 36.0, "Horizontal Offset (X)", &format!("{} px", s.offset_x), s.offset_x as f32, -400.0, 400.0, "offset_x");
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 164.0, cw - 36.0, "Vertical Offset (Y)", &format!("{} px", s.offset_y), s.offset_y as f32, -80.0, 180.0, "offset_y");
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 214.0, cw - 36.0, "Size Scale", &format!("{:.2}x", s.size_scale), s.size_scale, 0.75, 1.6, "size_scale");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 256.0, cw - 36.0, "Contour Border Mode", &[
                        ("Palette Border", s.contour_border_mode == ContourBorderMode::Default, Action::SetBorderMode(ContourBorderMode::Default)),
                        ("Accent Rim Glow", s.contour_border_mode == ContourBorderMode::Auto, Action::SetBorderMode(ContourBorderMode::Auto)),
                        ("Borderless", s.contour_border_mode == ContourBorderMode::Borderless, Action::SetBorderMode(ContourBorderMode::Borderless)),
                    ]);
                    y += 334.0;
                }
                NavTab::Themes => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    let tc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 210.0 };
                    self.draw_card(tc, "Lumora Theme Presets");
                    let cols = 4usize;
                    let gap = 10.0;
                    let tw = (cw - 36.0 - gap * 3.0) / cols as f32;
                    for (idx, p) in THEME_PALETTES.iter().enumerate() {
                        let r = idx / cols;
                        let col = idx % cols;
                        let tx = cx + 18.0 + (col as f32) * (tw + gap);
                        let ty = y + 46.0 + (r as f32) * 76.0;
                        let trc = D2D_RECT_F { left: tx, top: ty, right: tx + tw, bottom: ty + 68.0 };
                        let active = s.theme_preset.eq_ignore_ascii_case(p.id);
                        st.hits.push(HitBox { rect: trc, action: Action::SelectTheme(idx) });
                        if let (Ok(bg), Ok(bd)) = (
                            self.rt.CreateSolidColorBrush(&c(0x080C15, 1.0), None),
                            self.rt.CreateSolidColorBrush(&c(if active { 0x22D3EE } else { 0x334155 }, if active { 1.0 } else { 0.45 }), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: trc, radiusX: 10.0, radiusY: 10.0 };
                            self.rt.FillRoundedRectangle(&rr, &bg);
                            self.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.5 } else { 1.0 }, None);
                        }
                        let sw_w = (tw - 28.0) / 3.0;
                        for (si, hex) in [p.bg_hex, p.border_hex, p.accent_hex].iter().enumerate() {
                            let col_val = RgbaColor::from_hex(hex, RgbaColor::new(0.1, 0.1, 0.1, 1.0));
                            if let Ok(sbr) = self.rt.CreateSolidColorBrush(&rgba_to_d2d(col_val, 1.0), None) {
                                let sx0 = tx + 10.0 + (si as f32) * (sw_w + 4.0);
                                self.rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F { left: sx0, top: ty + 10.0, right: sx0 + sw_w, bottom: ty + 24.0 },
                                        radiusX: 4.0,
                                        radiusY: 4.0,
                                    },
                                    &sbr,
                                );
                            }
                        }
                        self.draw_text("Segoe UI Variable Text", p.name, D2D_RECT_F { left: tx + 10.0, top: ty + 32.0, right: tx + tw - 8.0, bottom: ty + 60.0 }, 11.2, if active { 2 } else { 1 }, 0, c(0xF1F5F9, 1.0));
                    }
                    y += 224.0;

                    let mc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 340.0 };
                    self.draw_card(mc, "Material Depth, Backdrop & Opacity");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Accent Source", &[
                        ("Auto (Media + Theme)", s.accent_mode == AccentMode::Auto, Action::SetAccentMode(AccentMode::Auto)),
                        ("Cobalt System", s.accent_mode == AccentMode::System, Action::SetAccentMode(AccentMode::System)),
                        ("Theme Hex", s.accent_mode == AccentMode::Custom, Action::SetAccentMode(AccentMode::Custom)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 108.0, cw - 36.0, "DWM Backdrop Material", &[
                        ("Solid Surface", s.backdrop_material == BackdropMaterial::None, Action::SetBackdrop(BackdropMaterial::None)),
                        ("DWM Blur", s.backdrop_material == BackdropMaterial::Blur, Action::SetBackdrop(BackdropMaterial::Blur)),
                        ("DWM Acrylic", s.backdrop_material == BackdropMaterial::Acrylic, Action::SetBackdrop(BackdropMaterial::Acrylic)),
                    ]);
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 174.0, cw - 36.0, "Pill Opacity", &format!("{:.0}%", s.pill_opacity * 100.0), s.pill_opacity, 0.4, 1.0, "pill_opacity");
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 224.0, cw - 36.0, "Accent Bloom", &format!("{:.1}x", s.accent_bloom), s.accent_bloom, 0.0, 2.0, "accent_bloom");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 278.0, cw - 36.0, "Drop Shadow", "Soft layered elevation shadow below the notch", s.drop_shadow, "drop_shadow");
                    y += 356.0;
                }
                NavTab::Motion => {
                    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 240.0 };
                    self.draw_card(c1, "Spring Physics & Refresh Pacing");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Animation Style", &[
                        ("Smooth", s.animation_style == AnimationStyle::Smooth, Action::SetAnimStyle(AnimationStyle::Smooth)),
                        ("Default", s.animation_style == AnimationStyle::Default, Action::SetAnimStyle(AnimationStyle::Default)),
                        ("Bouncy", s.animation_style == AnimationStyle::Bouncy, Action::SetAnimStyle(AnimationStyle::Bouncy)),
                        ("Snappy", s.animation_style == AnimationStyle::Snappy, Action::SetAnimStyle(AnimationStyle::Snappy)),
                    ]);
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 114.0, cw - 36.0, "Animation Speed", &format!("{:.2}x", s.animation_speed), s.animation_speed, 0.5, 2.0, "animation_speed");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 168.0, cw - 36.0, "Target Frame Rate", &[
                        ("Auto", s.target_fps == 0, Action::SetFps(0)),
                        ("60 FPS", s.target_fps == 60, Action::SetFps(60)),
                        ("120 FPS", s.target_fps == 120, Action::SetFps(120)),
                        ("144 FPS", s.target_fps == 144, Action::SetFps(144)),
                    ]);
                    y += 256.0;

                    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 230.0 };
                    self.draw_card(c2, "Media Scrubber & Audio Spectrum");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Progress Scrubber Style", &[
                        ("Slim", s.progress_style == ProgressStyle::Slim, Action::SetProgressStyle(ProgressStyle::Slim)),
                        ("Wavy", s.progress_style == ProgressStyle::Wavy, Action::SetProgressStyle(ProgressStyle::Wavy)),
                        ("Squiggle", s.progress_style == ProgressStyle::Squiggle, Action::SetProgressStyle(ProgressStyle::Squiggle)),
                        ("Bold Bar", s.progress_style == ProgressStyle::Bar, Action::SetProgressStyle(ProgressStyle::Bar)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 108.0, cw - 36.0, "WASAPI Spectrum Style", &[
                        ("Bars", s.spectrum_style == SpectrumStyle::Bars, Action::SetSpectrumStyle(SpectrumStyle::Bars)),
                        ("Orb", s.spectrum_style == SpectrumStyle::Orb, Action::SetSpectrumStyle(SpectrumStyle::Orb)),
                        ("Plasma", s.spectrum_style == SpectrumStyle::Plasma, Action::SetSpectrumStyle(SpectrumStyle::Plasma)),
                        ("LED", s.spectrum_style == SpectrumStyle::Led, Action::SetSpectrumStyle(SpectrumStyle::Led)),
                    ]);
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 174.0, cw - 36.0, "Clock in Collapsed Media Pill", "Show time alongside active media title", s.media_pill_clock, "media_pill_clock");
                    y += 246.0;
                }
                NavTab::Modules => {
                    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 540.0 };
                    self.draw_card(c1, "Active Windows Modules");
                    let mods: &[(&str, &str, bool, &'static str)] = &[
                        ("Media Player & Source Dock", "SMTC controls, artwork, and session switching", s.media, "media"),
                        ("Auto-Expand New Media", "Expand briefly when playback begins", s.media_auto_expand, "media_auto_expand"),
                        ("Volume & Mute HUD", "Live volume bar on hardware or shortcut changes", s.volume, "volume"),
                        ("Battery & Charging Alerts", "AC plug events and low-battery warnings", s.battery, "battery"),
                        ("Bluetooth Connection HUD", "Show paired device connection changes", s.bluetooth_indicator, "bluetooth_indicator"),
                        ("Windows Notifications", "Mirror incoming Windows toast alerts", s.notifications, "notifications"),
                        ("Respect Do Not Disturb", "Suppress notification banners during Focus Assist", s.notification_respect_dnd, "notification_respect_dnd"),
                        ("Clipboard Preview", "Show brief preview when text or links are copied", s.clipboard, "clipboard"),
                        ("Caps Lock & Num Lock", "Instant indicator badge when lock keys toggle", s.caps_lock, "caps_lock"),
                        ("Hardware Telemetry Tab", "Live CPU, RAM, and Network throughput bars", s.hardware_monitor, "hardware_monitor"),
                        ("Mic & Camera Privacy Dots", "Indicate active microphone and webcam access", s.privacy_dots, "privacy_dots"),
                    ];
                    for (i, (t, h, v, k)) in mods.iter().enumerate() {
                        self.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0 + (i as f32) * 44.0, cw - 36.0, t, h, *v, k);
                    }
                    y += 556.0;

                    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 320.0 };
                    self.draw_card(c2, "Interaction, Clock & Shortcuts");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Always on Top", "Keep Lumora Island above normal desktop windows", s.always_on_top, "always_on_top");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 86.0, cw - 36.0, "Expand on Hover", "Reveal dashboard or media controls on pointer hover", s.expand_on_hover, "expand_on_hover");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 132.0, cw - 36.0, "Show Seconds on Clock", "Display seconds on the idle pill clock", s.show_seconds, "show_seconds");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 182.0, cw - 36.0, "Clock Format", &[
                        ("Follow Windows", s.clock_format == ClockFormat::System, Action::SetClockFormat(ClockFormat::System)),
                        ("12-Hour", s.clock_format == ClockFormat::Hour12, Action::SetClockFormat(ClockFormat::Hour12)),
                        ("24-Hour", s.clock_format == ClockFormat::Hour24, Action::SetClockFormat(ClockFormat::Hour24)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 246.0, cw - 36.0, "Hide / Show Hotkey (+ D)", &[
                        ("Ctrl + Alt", s.hide_show_modifiers == "ctrl_alt", Action::SetHotkeyMod("ctrl_alt")),
                        ("Ctrl + Shift", s.hide_show_modifiers == "ctrl_shift", Action::SetHotkeyMod("ctrl_shift")),
                        ("Alt + Shift", s.hide_show_modifiers == "alt_shift", Action::SetHotkeyMod("alt_shift")),
                        ("Win + Alt", s.hide_show_modifiers == "win_alt", Action::SetHotkeyMod("win_alt")),
                    ]);
                    y += 336.0;
                }
                NavTab::About => {
                    let hero = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 236.0 };
                    self.draw_card(hero, "");
                    if let Some(ref banner) = self.banner_bmp {
                        let bw = 340.0;
                        let bh = 140.0;
                        let bx = cx + (cw - bw) * 0.5;
                        self.rt.DrawBitmap(
                            banner,
                            Some(&D2D_RECT_F { left: bx, top: y + 14.0, right: bx + bw, bottom: y + 14.0 + bh }),
                            1.0,
                            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                            None,
                        );
                    }
                    self.draw_text("Bahnschrift", &format!("LUMORA ISLAND  v{}", PRODUCT_VERSION), D2D_RECT_F { left: cx, top: y + 156.0, right: cx + cw, bottom: y + 180.0 }, 16.0, 2, 1, c(0xF1F5F9, 1.0));
                    self.draw_text("Segoe UI Variable Text", PRODUCT_TAGLINE, D2D_RECT_F { left: cx, top: y + 180.0, right: cx + cw, bottom: y + 202.0 }, 12.5, 2, 1, c(0x22D3EE, 0.96));
                    self.draw_text("Segoe UI Variable Text", &format!("Built by {} ({})", STUDIO_NAME, STUDIO_TAGLINE), D2D_RECT_F { left: cx, top: y + 203.0, right: cx + cw, bottom: y + 224.0 }, 11.5, 0, 1, c(0x94A3B8, 1.0));
                    y += 252.0;

                    let info = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 252.0 };
                    self.draw_card(info, "Studio & Architecture");
                    let rows = [
                        ("Tagline", PRODUCT_TAGLINE),
                        ("Engineering Collective", STUDIO_TEAM_SUMMARY),
                        ("Distribution Model", "$0.00 Free Forever, Zero Subscriptions, Zero Ads"),
                        ("Privacy & Telemetry", "Local-First Execution, Zero Telemetry, Zero Account Gates"),
                        ("Settings File", st.settings_path.as_str()),
                        ("License", LICENSE_SUMMARY),
                    ];
                    for (i, (k, v)) in rows.iter().enumerate() {
                        let ry = y + 46.0 + (i as f32) * 32.0;
                        self.draw_text("Segoe UI Variable Text", k, D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + 210.0, bottom: ry + 24.0 }, 12.0, 1, 0, c(0xF1F5F9, 1.0));
                        self.draw_text("Segoe UI Variable Text", v, D2D_RECT_F { left: cx + 215.0, top: ry, right: cx + cw - 18.0, bottom: ry + 24.0 }, 11.5, 0, 2, c(0x94A3B8, 1.0));
                    }
                    y += 268.0;
                }
            }

            let content_bottom = y + st.scroll_y;
            st.max_scroll = (content_bottom - (WIN_H - 18.0)).max(0.0);
            st.scroll_y = st.scroll_y.clamp(0.0, st.max_scroll);

            self.rt.PopAxisAlignedClip();

            if let Ok(frame_bd) = self.rt.CreateSolidColorBrush(&c(0x38BDF8, 0.25), None) {
                self.rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: 0.75, top: 0.75, right: WIN_W - 0.75, bottom: WIN_H - 0.75 },
                        radiusX: 10.0,
                        radiusY: 10.0,
                    },
                    &frame_bd,
                    1.2,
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

impl Drop for ControlUi {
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
    state: Arc<Mutex<ControlState>>,
    ui: ControlUi,
}

fn spawn_overlay_process() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let dedicated = dir.join("lumora-overlay.exe");
            if dedicated.exists() {
                let _ = std::process::Command::new(dedicated).spawn();
                return;
            }
        }
        let _ = std::process::Command::new(exe).arg("--overlay").spawn();
    }
}

fn apply_slider(st: &mut ControlState, key: &str, min: f32, max: f32, x_dip: f32, rect: D2D_RECT_F) {
    let w = (rect.right - rect.left - 8.0).max(1.0);
    let ratio = ((x_dip - (rect.left + 4.0)) / w).clamp(0.0, 1.0);
    let val = min + (max - min) * ratio;
    match key {
        "offset_x" => st.settings.offset_x = val.round() as i32,
        "offset_y" => st.settings.offset_y = val.round() as i32,
        "size_scale" => st.settings.size_scale = (val * 20.0).round() / 20.0,
        "pill_opacity" => st.settings.pill_opacity = (val * 50.0).round() / 50.0,
        "accent_bloom" => st.settings.accent_bloom = (val * 10.0).round() / 10.0,
        "animation_speed" => st.settings.animation_speed = (val * 20.0).round() / 20.0,
        _ => {}
    }
    let _ = storage::save_settings(&st.settings);
}

fn apply_action(hwnd: HWND, st: &mut ControlState, act: Action, x_dip: f32, rect: D2D_RECT_F) {
    let mut save = false;
    match act {
        Action::Minimize => unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        },
        Action::Close => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        Action::SelectTab(t) => {
            st.tab = t;
            st.scroll_y = 0.0;
        }
        Action::ToggleNotchVisibility => ipc::signal_toggle_visibility(),
        Action::RestartOverlay => {
            let _ = std::process::Command::new("taskkill")
                .args(["/IM", "lumora-overlay.exe", "/F"])
                .output();
            std::thread::sleep(std::time::Duration::from_millis(200));
            spawn_overlay_process();
            st.overlay_online = ipc::is_overlay_running();
        }
        Action::ResetDefaults => {
            st.settings = Settings::default();
            save = true;
        }
        Action::ToggleBool(key) => {
            match key {
                "enabled" => st.settings.enabled = !st.settings.enabled,
                "launch_at_startup" => {
                    st.settings.launch_at_startup = !st.settings.launch_at_startup;
                    if !st.portable {
                        let _ = storage::sync_startup_registry(st.settings.launch_at_startup, None);
                    }
                }
                "auto_hide_fullscreen" => st.settings.auto_hide_fullscreen = !st.settings.auto_hide_fullscreen,
                "drop_shadow" => st.settings.drop_shadow = !st.settings.drop_shadow,
                "media_pill_clock" => st.settings.media_pill_clock = !st.settings.media_pill_clock,
                "media" => st.settings.media = !st.settings.media,
                "media_auto_expand" => st.settings.media_auto_expand = !st.settings.media_auto_expand,
                "volume" => st.settings.volume = !st.settings.volume,
                "battery" => st.settings.battery = !st.settings.battery,
                "bluetooth_indicator" => st.settings.bluetooth_indicator = !st.settings.bluetooth_indicator,
                "notifications" => st.settings.notifications = !st.settings.notifications,
                "notification_respect_dnd" => st.settings.notification_respect_dnd = !st.settings.notification_respect_dnd,
                "clipboard" => st.settings.clipboard = !st.settings.clipboard,
                "caps_lock" => st.settings.caps_lock = !st.settings.caps_lock,
                "hardware_monitor" => st.settings.hardware_monitor = !st.settings.hardware_monitor,
                "privacy_dots" => st.settings.privacy_dots = !st.settings.privacy_dots,
                "always_on_top" => st.settings.always_on_top = !st.settings.always_on_top,
                "expand_on_hover" => st.settings.expand_on_hover = !st.settings.expand_on_hover,
                "show_seconds" => st.settings.show_seconds = !st.settings.show_seconds,
                _ => {}
            }
            save = true;
        }
        Action::SetShape(v) => {
            st.settings.shape_style = v;
            save = true;
        }
        Action::SetPosition(v) => {
            st.settings.position = v;
            save = true;
        }
        Action::SetMonitor(v) => {
            st.settings.target_monitor = v;
            save = true;
        }
        Action::SetBorderMode(v) => {
            st.settings.contour_border_mode = v;
            save = true;
        }
        Action::SetAccentMode(v) => {
            st.settings.accent_mode = v;
            save = true;
        }
        Action::SetBackdrop(v) => {
            st.settings.backdrop_material = v;
            save = true;
        }
        Action::SetAnimStyle(v) => {
            st.settings.animation_style = v;
            save = true;
        }
        Action::SetFps(v) => {
            st.settings.target_fps = v;
            save = true;
        }
        Action::SetProgressStyle(v) => {
            st.settings.progress_style = v;
            save = true;
        }
        Action::SetSpectrumStyle(v) => {
            st.settings.spectrum_style = v;
            save = true;
        }
        Action::SetClockFormat(v) => {
            st.settings.clock_format = v;
            save = true;
        }
        Action::SetHotkeyMod(v) => {
            st.settings.hide_show_modifiers = v.to_string();
            save = true;
        }
        Action::SelectTheme(idx) => {
            if let Some(t) = THEME_PALETTES.get(idx) {
                st.settings.apply_theme_preset(t.id);
                save = true;
            }
        }
        Action::Slider(key, min, max) => {
            st.dragging_slider = Some((rect, key, min, max));
            apply_slider(st, key, min, max, x_dip, rect);
        }
    }
    if save {
        let _ = storage::save_settings(&st.settings);
    }
}

unsafe extern "system" fn control_wnd_proc(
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
            if y_dip < 74.0 && x_dip > SIDE_W && x_dip < WIN_W - 224.0 {
                return LRESULT(HTCAPTION as isize);
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let mut st = ctx.state.lock().unwrap();
            if let Some((rc, key, min, max)) = st.dragging_slider {
                apply_slider(&mut st, key, min, max, x, rc);
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            let hov = st
                .hits
                .iter()
                .position(|h| x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom);
            if st.hovered_idx != hov {
                st.hovered_idx = hov;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let mut st = ctx.state.lock().unwrap();
            if let Some(hit) = st
                .hits
                .iter()
                .find(|h| x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom)
                .map(|h| (h.rect, h.action))
            {
                if matches!(hit.1, Action::Slider(_, _, _)) {
                    apply_action(hwnd, &mut st, hit.1, x, hit.0);
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / ctx.ui.dpi_scale;
            let mut st = ctx.state.lock().unwrap();
            if st.dragging_slider.take().is_some() {
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if let Some((rc, act)) = st
                .hits
                .iter()
                .find(|h| x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom)
                .map(|h| (h.rect, h.action))
            {
                apply_action(hwnd, &mut st, act, x, rc);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            let mut st = ctx.state.lock().unwrap();
            st.scroll_y = (st.scroll_y - (delta / 120.0) * 42.0).clamp(0.0, st.max_scroll);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_TIMER => {
            let mut st = ctx.state.lock().unwrap();
            let online = ipc::is_overlay_running();
            if st.overlay_online != online {
                st.overlay_online = online;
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

fn main() {
    if std::env::args().any(|a| a == "--overlay") {
        lumora_overlay::run_overlay_blocking();
        return;
    }

    if !ipc::is_overlay_running() {
        spawn_overlay_process();
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let class_name = wide("LumoraIslandControlWindow");
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(control_wnd_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let scr_w = GetSystemMetrics(SM_CXSCREEN);
        let scr_h = GetSystemMetrics(SM_CYSCREEN);
        let title = wide("Lumora Island Control Center");
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            (scr_w - WIN_W as i32) / 2,
            (scr_h - WIN_H as i32) / 2,
            WIN_W as i32,
            WIN_H as i32,
            None,
            None,
            hinst,
            None,
        )
        .expect("Failed creating Lumora Control Center window");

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
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(hicon.0 as isize),
            );
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(hicon.0 as isize),
            );
        }

        let ui = ControlUi::new(hwnd).expect("Failed initializing Direct2D Control Center UI");
        let scaled_w = (WIN_W * ui.dpi_scale).round() as i32;
        let scaled_h = (WIN_H * ui.dpi_scale).round() as i32;
        let _ = SetWindowPos(
            hwnd,
            None,
            (scr_w - scaled_w) / 2,
            (scr_h - scaled_h) / 2,
            scaled_w,
            scaled_h,
            SWP_NOACTIVATE,
        );

        let state = Arc::new(Mutex::new(ControlState {
            tab: NavTab::Overview,
            scroll_y: 0.0,
            max_scroll: 0.0,
            settings: storage::load_settings(),
            overlay_online: ipc::is_overlay_running(),
            portable: storage::is_portable_mode(),
            settings_path: storage::settings_path().to_string_lossy().to_string(),
            hovered_idx: None,
            dragging_slider: None,
            hits: Vec::new(),
        }));

        let ctx = Box::new(AppCtx {
            state: Arc::clone(&state),
            ui,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);

        let _ = SetTimer(hwnd, 1, 1200, None);
        let _ = ShowWindow(hwnd, SW_SHOW);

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
