use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::time::Instant;

use lumora_core::{
    ClockFormat, ContourBorderMode, EdgeLightMode, LumoraUserData, ProgressStyle, RgbaColor,
    Settings, ShapeStyle, SpectrumStyle, find_avatar, storage,
};
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{POINT, SIZE, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Bitmap,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

use crate::state::{IslandKind, SPECTRUM_BANDS, SharedState};

pub const RENDER_PAD_X: f32 = 28.0;
pub const RENDER_PAD_Y: f32 = 22.0;

#[derive(Debug, Clone, Copy)]
pub struct HitTarget {
    pub rect: D2D_RECT_F,
    pub action: HitAction,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitAction {
    MediaTogglePlay,
    MediaNext,
    MediaPrev,
    MediaScrub,
    MediaVolDelta(f32),
    SelectSource(usize),
    SelectTab(usize),
    TimerPreset(u32),
    TimerTogglePause,
    TimerStop,
    OpenControl,
    CollapseNotch,
    ShelfStack(bool),
    OpenShelfItem(usize),
    RemoveShelfItem(usize),
    ClearShelfStack,
    PinClip(u64),
    CopyClip(u64),
    ToggleClearIncludePinned,
    ClearClipboard,
    ToggleNote(u64),
    ToggleReminder(u64),
    ToggleWifiRadio,
    ToggleBluetoothRadio,
    ToggleNightLight,
    BrightnessStep(i32),
    LauncherRun(usize),
    ToggleOverviewAlerts,
    DismissNotif(u64),
    DismissActiveToast,
    ClearAllNotifs,
    ScrollList(i32),
    LaunchQuickTool(u8),
    ActivateTrayApp(usize),
    CloseCommandBar,
    ToggleKeepAwake,
    ToggleMicMute,
    QuickLookShelf(usize),
    BeamShelfQr(usize),
    CloseBeamQr,
    LaunchWebSite(usize),
    SaveWindowLayoutNow,
    RestoreWindowLayout(usize),
    ShuffleWallpaper,
    RunDesktopTool(u8),
    ToggleWindowsTheme,
    PrevPage,
    NextPage,
    ToggleHomeWorkMode,
    ToggleRetroCassette,
    ToggleNotchLightMode,
    AddWaterMl(i32),
    ResetWater,
    SetFocusMode(u8),
    SetFocusMinutes(u32),
    StopwatchToggle,
    StopwatchReset,
    SetClipFilter(u8),
    SetShelfViewClips(bool),
    ToggleFinanceType,
    LogFinancePreset(usize),
    ClearFinance,
    ToggleTransferMode,
    OpenAskCommandBar,
}

#[inline]
fn d2d_color(c: RgbaColor, alpha_mul: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: (c.a * alpha_mul).clamp(0.0, 1.0),
    }
}

pub struct IslandRenderer {
    d2d_factory: ID2D1Factory,
    pub(crate) dwrite_factory: IDWriteFactory,
    dc_target: ID2D1DCRenderTarget,
    pub(crate) render_target: ID2D1RenderTarget,
    mem_dc: HDC,
    dib_bitmap: HBITMAP,
    dib_width: i32,
    dib_height: i32,
    pub(crate) cached_art_gen: u64,
    pub(crate) cached_art_bitmap: Option<ID2D1Bitmap>,
    cached_avatar_key: String,
    pub(crate) cached_avatar_bitmap: Option<ID2D1Bitmap>,
    fmt_cache: RefCell<HashMap<(u64, u32, bool, u32, bool), IDWriteTextFormat>>,
    pub hit_targets: Vec<HitTarget>,
    pub last_scrubber_rect: Option<D2D_RECT_F>,
}

impl IslandRenderer {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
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
            let dc_target = d2d_factory.CreateDCRenderTarget(&rt_props)?;
            let render_target: ID2D1RenderTarget = dc_target.cast()?;
            let mem_dc = CreateCompatibleDC(HDC::default());

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                dc_target,
                render_target,
                mem_dc,
                dib_bitmap: HBITMAP::default(),
                dib_width: 0,
                dib_height: 0,
                cached_art_gen: 0,
                cached_art_bitmap: None,
                cached_avatar_key: String::new(),
                cached_avatar_bitmap: None,
                fmt_cache: RefCell::new(HashMap::with_capacity(24)),
                hit_targets: Vec::new(),
                last_scrubber_rect: None,
            })
        }
    }

    fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.dib_width == w && self.dib_height == h && !self.dib_bitmap.is_invalid() {
            return true;
        }
        unsafe {
            if !self.dib_bitmap.is_invalid() {
                let _ = DeleteObject(self.dib_bitmap);
                self.dib_bitmap = HBITMAP::default();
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
                self.dib_bitmap = bmp;
                self.dib_width = w;
                self.dib_height = h;
                let rc = windows::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                };
                if self.dc_target.BindDC(self.mem_dc, &rc).is_ok() {
                    return true;
                }
            }
        }
        false
    }

    fn text_format_inner(
        &self,
        font_family: &str,
        size: f32,
        bold: bool,
        align: u32,
        wrap: bool,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let family = if font_family.trim().is_empty() {
            "Segoe UI Variable Display"
        } else {
            font_family.trim()
        };
        let fam_hash = family.bytes().fold(0xcbf29ce484222325u64, |a, b| (a ^ b as u64).wrapping_mul(0x100000001b3));
        let key = (fam_hash, (size * 10.0).round() as u32, bold, align, wrap);
        if let Some(cached) = self.fmt_cache.borrow().get(&key) {
            return Ok(cached.clone());
        }
        let wide_family: Vec<u16> = OsStr::new(family).encode_wide().chain(Some(0)).collect();
        let locale: Vec<u16> = OsStr::new("en-US").encode_wide().chain(Some(0)).collect();
        let weight = if bold {
            DWRITE_FONT_WEIGHT_BOLD
        } else {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        };
        unsafe {
            let fmt = self.dwrite_factory.CreateTextFormat(
                PCWSTR(wide_family.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(locale.as_ptr()),
            )?;
            let text_align = match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(text_align);
            let _ = fmt.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_EMERGENCY_BREAK
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            let mut map = self.fmt_cache.borrow_mut();
            if map.len() > 64 {
                map.clear();
            }
            map.insert(key, fmt.clone());
            Ok(fmt)
        }
    }

    pub(crate) fn text_format(
        &self,
        font_family: &str,
        size: f32,
        bold: bool,
        align: u32,
    ) -> windows::core::Result<IDWriteTextFormat> {
        self.text_format_inner(font_family, size, bold, align, false)
    }

    pub(crate) fn text_format_wrapped(
        &self,
        font_family: &str,
        size: f32,
        bold: bool,
        align: u32,
    ) -> windows::core::Result<IDWriteTextFormat> {
        self.text_format_inner(font_family, size, bold, align, true)
    }

    pub(crate) fn brush(&self, c: RgbaColor, alpha_mul: f32) -> windows::core::Result<ID2D1SolidColorBrush> {
        unsafe { self.render_target.CreateSolidColorBrush(&d2d_color(c, alpha_mul), None) }
    }

    pub(crate) fn draw_text(
        &self,
        text: &str,
        rect: D2D_RECT_F,
        fmt: &IDWriteTextFormat,
        brush: &ID2D1SolidColorBrush,
    ) {
        let wide: Vec<u16> = OsStr::new(text).encode_wide().collect();
        unsafe {
            self.render_target.DrawText(
                &wide,
                fmt,
                &rect,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn sync_album_art(&mut self, state: &SharedState) {
        if state.media.art_generation == self.cached_art_gen {
            return;
        }
        self.cached_art_gen = state.media.art_generation;
        self.cached_art_bitmap = None;
        if let Some(ref art) = state.media.art_rgba {
            if art.width > 0 && art.height > 0 && art.bgra.len() >= (art.width * art.height * 4) as usize {
                let props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                unsafe {
                    if let Ok(bmp) = self.render_target.CreateBitmap(
                        D2D_SIZE_U {
                            width: art.width,
                            height: art.height,
                        },
                        Some(art.bgra.as_ptr().cast()),
                        art.width * 4,
                        &props,
                    ) {
                        self.cached_art_bitmap = Some(bmp);
                    }
                }
            }
        }
    }

    fn sync_avatar_bitmap(&mut self, settings: &Settings, user_data: &LumoraUserData) {
        let key = if settings.avatar_id.eq_ignore_ascii_case("custom") {
            format!(
                "custom:{}",
                user_data.custom_avatar_file.as_deref().unwrap_or("")
            )
        } else {
            settings.avatar_id.clone()
        };
        if key == self.cached_avatar_key && self.cached_avatar_bitmap.is_some() {
            return;
        }
        self.cached_avatar_key = key;
        self.cached_avatar_bitmap = None;

        let custom_bytes;
        let bytes: &[u8] = if settings.avatar_id.eq_ignore_ascii_case("custom") {
            custom_bytes = storage::load_custom_avatar_png();
            if let Some(ref b) = custom_bytes {
                b.as_slice()
            } else {
                find_avatar("boy_01").png_bytes
            }
        } else {
            find_avatar(&settings.avatar_id).png_bytes
        };

        unsafe {
            use windows::Win32::Graphics::Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
                WICDecodeMetadataCacheOnDemand,
            };
            use windows::Win32::System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            };

            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let Ok(wic): windows::core::Result<IWICImagingFactory> =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
            else {
                return;
            };
            let Ok(stream) = wic.CreateStream() else {
                return;
            };
            if stream.InitializeFromMemory(bytes).is_err() {
                return;
            }
            let Ok(dec) = wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            ) else {
                return;
            };
            let Ok(frame) = dec.GetFrame(0) else {
                return;
            };
            let Ok(conv) = wic.CreateFormatConverter() else {
                return;
            };
            if conv
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .is_err()
            {
                return;
            }
            let (mut w, mut h) = (0u32, 0u32);
            let _ = conv.GetSize(&mut w, &mut h);
            if w == 0 || h == 0 {
                return;
            }
            let stride = w * 4;
            let mut px = vec![0u8; (stride * h) as usize];
            if conv.CopyPixels(std::ptr::null(), stride, &mut px).is_err() {
                return;
            }
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            if let Ok(bmp) = self.render_target.CreateBitmap(
                D2D_SIZE_U { width: w, height: h },
                Some(px.as_ptr().cast()),
                stride,
                &props,
            ) {
                self.cached_avatar_bitmap = Some(bmp);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_frame(
        &mut self,
        hwnd: windows::Win32::Foundation::HWND,
        win_x: i32,
        win_y: i32,
        pill_w: f32,
        pill_h: f32,
        scale: f32,
        opacity: f32,
        kind: IslandKind,
        expanded: bool,
        active_tab: usize,
        hovered_btn: Option<usize>,
        settings: &Settings,
        state: &SharedState,
        user_data: &LumoraUserData,
        _now: Instant,
        time_sec: f64,
    ) {
        self.hit_targets.clear();
        self.last_scrubber_rect = None;

        let total_w = ((pill_w + RENDER_PAD_X * 2.0) * scale).ceil() as i32;
        let total_h = ((pill_h + RENDER_PAD_Y * 2.0) * scale).ceil() as i32;
        if !self.ensure_surface(total_w, total_h) {
            return;
        }

        self.sync_album_art(state);
        self.sync_avatar_bitmap(settings, user_data);

        let mut colors = settings.resolved_colors();
        if settings.notch_light_mode {
            colors.bg = RgbaColor::from_hex("#F4F6FC", colors.bg);
            colors.fg = RgbaColor::from_hex("#0B0F17", colors.fg);
            colors.secondary = RgbaColor::from_hex("#525B6E", colors.secondary);
            colors.border = RgbaColor::from_hex("#D2DAE8", colors.border);
        } else if settings.accent_from_wallpaper {
            let (wbg, _) = lumora_core::wallpapers::extract_wallpaper_accent_hex(&settings.active_wallpaper_id);
            colors.bg = RgbaColor::from_hex(wbg, colors.bg);
        }
        let accent = match settings.accent_mode {
            lumora_core::AccentMode::Auto => {
                if let Some(ma) = state.media.accent {
                    ma
                } else if settings.accent_from_wallpaper {
                    let (_, wrim) = lumora_core::wallpapers::extract_wallpaper_accent_hex(&settings.active_wallpaper_id);
                    RgbaColor::from_hex(wrim, colors.accent)
                } else {
                    colors.accent
                }
            }
            lumora_core::AccentMode::System => RgbaColor::from_hex("#1D63FF", colors.accent),
            lumora_core::AccentMode::Custom => colors.accent,
        };

        let fill_alpha = if settings.backdrop_material != lumora_core::BackdropMaterial::None {
            settings.backdrop_fill_opacity
        } else {
            settings.pill_opacity
        };

        let is_notch = matches!(settings.shape_style, ShapeStyle::Notch | ShapeStyle::Line)
            && !settings.position.is_bottom();
        let corner_r = match settings.shape_style {
            ShapeStyle::Win11 => 14.0,
            ShapeStyle::Line => (pill_h * 0.45).min(18.0),
            ShapeStyle::Notch => (pill_h * 0.42).min(24.0),
            ShapeStyle::Pill => (pill_h * 0.5).min(28.0),
        };

        let content = D2D_RECT_F {
            left: RENDER_PAD_X,
            top: if is_notch { 0.0 } else { RENDER_PAD_Y },
            right: RENDER_PAD_X + pill_w,
            bottom: (if is_notch { 0.0 } else { RENDER_PAD_Y }) + pill_h,
        };

        unsafe {
            self.render_target.BeginDraw();
            self.render_target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let scale_mtx = windows::Foundation::Numerics::Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: 0.0,
                M32: 0.0,
            };
            self.render_target.SetTransform(&scale_mtx);

            // Soft layered drop shadow
            if settings.drop_shadow {
                for i in 1..=3 {
                    let spread = (i as f32) * 3.5;
                    let shadow_rect = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: content.left - spread * if is_notch { 0.35 } else { 0.5 },
                            top: if is_notch { content.top - corner_r } else { content.top + (i as f32) * 1.8 },
                            right: content.right + spread * if is_notch { 0.35 } else { 0.5 },
                            bottom: content.bottom + spread,
                        },
                        radiusX: corner_r + spread * 0.4,
                        radiusY: corner_r + spread * 0.4,
                    };
                    if let Ok(sh_br) = self.brush(RgbaColor::new(0.0, 0.0, 0.0, 0.22 / (i as f32)), opacity) {
                        self.render_target.FillRoundedRectangle(&shadow_rect, &sh_br);
                    }
                }
            }

            // Build silhouette geometry (notch flattens top edge; pill/w11 use rounded rect)
            let pill_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: content.left,
                    top: if is_notch { content.top - corner_r } else { content.top },
                    right: content.right,
                    bottom: content.bottom,
                },
                radiusX: corner_r,
                radiusY: corner_r,
            };

            let mut notch_geo: Option<ID2D1PathGeometry> = None;
            if is_notch {
                if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = geo.Open() {
                        let ear = (corner_r * 0.45).min(10.0);
                        sink.BeginFigure(
                            D2D_POINT_2F {
                                x: content.left - ear,
                                y: content.top,
                            },
                            D2D1_FIGURE_BEGIN_FILLED,
                        );
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: content.left, y: content.top },
                            point2: D2D_POINT_2F { x: content.left, y: content.top + ear },
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: content.left,
                            y: content.bottom - corner_r,
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: content.left, y: content.bottom },
                            point2: D2D_POINT_2F { x: content.left + corner_r, y: content.bottom },
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: content.right - corner_r,
                            y: content.bottom,
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: content.right, y: content.bottom },
                            point2: D2D_POINT_2F { x: content.right, y: content.bottom - corner_r },
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: content.right,
                            y: content.top + ear,
                        });
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: D2D_POINT_2F { x: content.right, y: content.top },
                            point2: D2D_POINT_2F { x: content.right + ear, y: content.top },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();

                        if let Ok(bg_br) = self.brush(colors.bg, fill_alpha * opacity) {
                            self.render_target.FillGeometry(&geo, &bg_br, None);
                        }
                        if settings.material_depth && settings.accent_bloom > 0.01 {
                            if let Some(lg) = self.create_accent_wash_brush(
                                content,
                                accent,
                                0.14 * settings.accent_bloom * opacity,
                            ) {
                                self.render_target.FillGeometry(&geo, &lg, None);
                            }
                        }
                        self.paint_border_geo(&geo, settings, colors.border, accent, opacity, content);
                        notch_geo = Some(geo);
                    }
                } else if let Ok(bg_br) = self.brush(colors.bg, fill_alpha * opacity) {
                    self.render_target.FillRoundedRectangle(&pill_rr, &bg_br);
                }
            } else {
                crate::glass::draw_liquid_glass_panel(
                    &self.render_target,
                    pill_rr.rect,
                    corner_r,
                    colors.bg,
                    crate::glass::wallpaper_refraction_accent(settings),
                    if settings.contour_border_mode == ContourBorderMode::Auto {
                        RgbaColor::new(
                            accent.r * 0.28 + 0.72,
                            accent.g * 0.28 + 0.72,
                            accent.b * 0.28 + 0.72,
                            0.24,
                        )
                    } else if settings.contour_border_mode == ContourBorderMode::Borderless {
                        colors.bg
                    } else {
                        colors.border
                    },
                    fill_alpha * opacity,
                    settings.glass_refraction,
                );
            }

            // Content clip & dispatch
            let _ = self.render_target.PushAxisAlignedClip(
                &content,
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );

            match kind {
                IslandKind::ParkedShelf => self.draw_parked_shelf(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Volume => self.draw_volume(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Brightness => self.draw_brightness(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Battery => self.draw_battery(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Bluetooth => self.draw_bluetooth(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::CapsLock => self.draw_capslock(content, state, colors.fg, accent, settings, opacity),
                IslandKind::Clipboard => self.draw_clipboard(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Notification => self.draw_notification(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::DoNotDisturb => self.draw_dnd(content, state, colors.fg, accent, settings, opacity),
                IslandKind::Timer => self.draw_timer(content, state, colors.fg, colors.secondary, accent, settings, opacity),
                IslandKind::Media => {
                    if expanded {
                        self.draw_media_expanded(
                            content, state, colors.fg, colors.secondary, accent, hovered_btn, active_tab, settings, opacity, time_sec,
                        );
                    } else {
                        self.draw_media_pill(content, state, colors.fg, colors.secondary, accent, settings, opacity, time_sec);
                    }
                }
                IslandKind::Idle => {
                    if expanded {
                        crate::renderer_v2::draw_expanded_v2(
                            self, content, state, user_data, colors.fg, colors.secondary, accent, active_tab, settings, opacity, time_sec,
                        );
                    } else if pill_h <= 14.0 {
                        // Ultra-slim resting line
                        if let Ok(line_br) = self.brush(accent, 0.72 * opacity) {
                            let bar = D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: content.left + 26.0,
                                    top: content.bottom - 4.0,
                                    right: content.right - 26.0,
                                    bottom: content.bottom - 1.5,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            };
                            self.render_target.FillRoundedRectangle(&bar, &line_br);
                        }
                    } else {
                        self.draw_idle_pill(content, state, colors.fg, colors.secondary, accent, settings, opacity, time_sec);
                    }
                }
            }

            self.render_target.PopAxisAlignedClip();
            self.paint_edge_light(
                content,
                corner_r,
                notch_geo.as_ref(),
                accent,
                state,
                settings,
                opacity,
                time_sec,
            );
            let _ = self.render_target.EndDraw(None, None);

            // Present via UpdateLayeredWindow
            let src_pt = POINT { x: 0, y: 0 };
            let dst_pt = POINT { x: win_x, y: win_y };
            let win_size = SIZE {
                cx: total_w,
                cy: total_h,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                HDC::default(),
                Some(&dst_pt),
                Some(&win_size),
                self.mem_dc,
                Some(&src_pt),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    unsafe fn create_accent_wash_brush(
        &self,
        rect: D2D_RECT_F,
        accent: RgbaColor,
        strength: f32,
    ) -> Option<ID2D1LinearGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: d2d_color(accent, strength),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: d2d_color(accent, 0.0),
            },
        ];
        let coll = self
            .render_target
            .CreateGradientStopCollection(
                &stops,
                windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2,
                windows::Win32::Graphics::Direct2D::D2D1_EXTEND_MODE_CLAMP,
            )
            .ok()?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F {
                x: (rect.left + rect.right) * 0.5,
                y: rect.top,
            },
            endPoint: D2D_POINT_2F {
                x: (rect.left + rect.right) * 0.5,
                y: rect.bottom,
            },
        };
        self.render_target
            .CreateLinearGradientBrush(&props, None, &coll)
            .ok()
    }

    unsafe fn paint_border_geo(
        &self,
        geo: &windows::Win32::Graphics::Direct2D::ID2D1PathGeometry,
        settings: &Settings,
        border: RgbaColor,
        accent: RgbaColor,
        opacity: f32,
        rect: D2D_RECT_F,
    ) {
        if settings.contour_border_mode == ContourBorderMode::Borderless {
            return;
        }
        let col = if settings.contour_border_mode == ContourBorderMode::Auto {
            RgbaColor::new(
                accent.r * 0.25 + 0.75,
                accent.g * 0.25 + 0.75,
                accent.b * 0.25 + 0.75,
                0.28,
            )
        } else {
            border
        };
        let rim_stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: (col.r * 0.65 + 0.35).min(1.0),
                    g: (col.g * 0.65 + 0.35).min(1.0),
                    b: (col.b * 0.65 + 0.35).min(1.0),
                    a: (0.42 * settings.glass_refraction * opacity).clamp(0.15, 0.72),
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.48,
                color: d2d_color(col, 0.68 * opacity),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: (0.28 * settings.glass_refraction * opacity).clamp(0.10, 0.55),
                },
            },
        ];
        if let Ok(coll) = self.render_target.CreateGradientStopCollection(
            &rim_stops,
            windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2,
            windows::Win32::Graphics::Direct2D::D2D1_EXTEND_MODE_CLAMP,
        ) {
            let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: rect.left, y: rect.top },
                endPoint: D2D_POINT_2F { x: rect.right, y: rect.bottom },
            };
            if let Ok(lbr) = self.render_target.CreateLinearGradientBrush(&lp, None, &coll) {
                self.render_target.DrawGeometry(geo, &lbr, 1.15, None);
                return;
            }
        }
        if let Ok(br) = self.brush(col, opacity) {
            self.render_target.DrawGeometry(geo, &br, 1.05, None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_edge_light(
        &self,
        rect: D2D_RECT_F,
        corner_r: f32,
        notch_geo: Option<&ID2D1PathGeometry>,
        accent: RgbaColor,
        state: &SharedState,
        settings: &Settings,
        opacity: f32,
        time_sec: f64,
    ) {
        match settings.edge_light_mode {
            EdgeLightMode::Off => {}
            EdgeLightMode::Breathe | EdgeLightMode::AudioPulse => {
                let amp = if settings.edge_light_mode == EdgeLightMode::AudioPulse {
                    let avg = state.spectrum_bands.iter().sum::<f32>() / (state.spectrum_bands.len() as f32);
                    (0.25 + avg * 1.8).clamp(0.18, 0.95)
                } else {
                    0.32 + 0.45 * (0.5 + 0.5 * (time_sec as f32 * 2.1).sin())
                };
                if let Ok(br) = self.brush(accent, amp * opacity) {
                    if let Some(geo) = notch_geo {
                        self.render_target.DrawGeometry(geo, &br, 2.0, None);
                    } else {
                        self.render_target.DrawRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: rect.left + 0.25,
                                    top: rect.top + 0.25,
                                    right: rect.right - 0.25,
                                    bottom: rect.bottom - 0.25,
                                },
                                radiusX: corner_r,
                                radiusY: corner_r,
                            },
                            &br,
                            1.8,
                            None,
                        );
                    }
                }
            }
            EdgeLightMode::Comet | EdgeLightMode::TwinComets => {
                let pad = corner_r.max(14.0);
                let span = (rect.right - rect.left - pad * 2.0 - 36.0).max(16.0);
                let t = (time_sec as f32 * 0.45).fract();
                let x0 = rect.left + pad + t * span;
                if let Ok(br) = self.brush(accent, 0.92 * opacity) {
                    self.render_target.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: x0,
                                top: rect.bottom - 2.5,
                                right: (x0 + 36.0).min(rect.right - pad),
                                bottom: rect.bottom - 0.5,
                            },
                            radiusX: 1.5,
                            radiusY: 1.5,
                        },
                        &br,
                    );
                    if settings.edge_light_mode == EdgeLightMode::TwinComets && notch_geo.is_none() {
                        let x1 = rect.right - pad - t * span;
                        self.render_target.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: (x1 - 36.0).max(rect.left + pad),
                                    top: rect.top + 0.5,
                                    right: x1,
                                    bottom: rect.top + 2.5,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            },
                            &br,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn draw_avatar_circle(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        settings: &Settings,
        accent: RgbaColor,
        fg: RgbaColor,
        opacity: f32,
    ) {
        if !settings.avatar_ring_hex.eq_ignore_ascii_case("transparent") {
            let ring_col = RgbaColor::from_hex(&settings.avatar_ring_hex, accent);
            if let Ok(ring_br) = self.brush(ring_col, 0.92 * opacity) {
                self.render_target.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy },
                        radiusX: radius + 1.8,
                        radiusY: radius + 1.8,
                    },
                    &ring_br,
                );
            }
        }
        if let Some(ref bmp) = self.cached_avatar_bitmap {
            let dst = D2D_RECT_F {
                left: cx - radius,
                top: cy - radius,
                right: cx + radius,
                bottom: cy + radius,
            };
            self.render_target.DrawBitmap(
                bmp,
                Some(&dst),
                opacity,
                windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        } else {
            self.draw_lumora_emblem(cx, cy, accent, fg, opacity, 0.0);
        }
    }

    unsafe fn draw_lumora_emblem(&self, cx: f32, cy: f32, accent: RgbaColor, fg: RgbaColor, opacity: f32, time_sec: f64) {
        let pulse = 0.72 + 0.28 * (time_sec as f32 * 2.2).sin();
        if let Ok(glow_br) = self.brush(accent, 0.25 * pulse * opacity) {
            self.render_target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: 9.0,
                    radiusY: 9.0,
                },
                &glow_br,
            );
        }
        if let Ok(bar_br) = self.brush(fg, 0.92 * opacity) {
            for (idx, h) in [4.0f32, 7.0, 10.0].iter().enumerate() {
                let bx = cx - 4.5 + (idx as f32) * 3.5;
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: bx,
                        top: cy + 5.0 - h,
                        right: bx + 2.2,
                        bottom: cy + 5.0,
                    },
                    radiusX: 1.0,
                    radiusY: 1.0,
                };
                self.render_target.FillRoundedRectangle(&rr, &bar_br);
            }
        }
    }

    unsafe fn draw_resting_privacy_dots(
        &self,
        cy: f32,
        mut rx: f32,
        state: &SharedState,
        settings: &Settings,
        opacity: f32,
        time_sec: f64,
    ) -> f32 {
        let colors = settings.resolved_colors();
        let pulse = if settings.privacy_dots_pulse {
            0.72 + 0.28 * (time_sec as f32 * 4.0).sin()
        } else {
            1.0
        };
        if settings.privacy_dots && settings.privacy_dots_cam && state.privacy.cam_active {
            if let Ok(glow) = self.brush(colors.cam_dot, opacity * 0.26 * pulse) {
                self.render_target.FillEllipse(
                    &D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: cy }, radiusX: 8.5, radiusY: 8.5 },
                    &glow,
                );
            }
            if let Ok(br) = self.brush(colors.cam_dot, opacity) {
                self.render_target.FillEllipse(
                    &D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: cy }, radiusX: 5.5, radiusY: 5.5 },
                    &br,
                );
            }
            rx -= 15.0;
        }
        if settings.privacy_dots && settings.privacy_dots_mic && state.privacy.mic_active {
            if let Ok(glow) = self.brush(colors.mic_dot, opacity * 0.28 * pulse) {
                self.render_target.FillEllipse(
                    &D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: cy }, radiusX: 8.5, radiusY: 8.5 },
                    &glow,
                );
            }
            if let Ok(br) = self.brush(colors.mic_dot, opacity) {
                self.render_target.FillEllipse(
                    &D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: cy }, radiusX: 5.5, radiusY: 5.5 },
                    &br,
                );
            }
            rx -= 15.0;
        }
        rx
    }

    pub(crate) unsafe fn draw_battery_ring(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        pct: u8,
        charging: bool,
        opacity: f32,
    ) {
        draw_battery_ring_on_rt(&self.render_target, cx, cy, radius, pct, charging, opacity);
    }

    unsafe fn draw_idle_pill(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
        time_sec: f64,
    ) {
        let cy = (rect.top + rect.bottom) * 0.5;
        // Left: Circular Battery Ring + Companion Face or blinking pill eyes
        self.draw_battery_ring(rect.left + 18.0, cy, 8.2, state.battery.percent, state.battery.charging, opacity);

        let now = local_system_time();
        let clock_str = format_clock(&now, settings);
        let date_str = format!(
            "{} {:02} {}",
            short_weekday(now.wDayOfWeek),
            now.wDay,
            short_month(now.wMonth)
        );
        let display = if settings.date_first {
            format!("{}  {}", date_str, clock_str)
        } else {
            format!("{}  {}", clock_str, date_str)
        };

        let mut rx = self.draw_resting_privacy_dots(cy, rect.right - 14.0, state, settings, opacity, time_sec);
        // Right: Lumora Companion Face Badge (kept per user request)
        self.draw_avatar_circle(rx - 10.0, cy, 10.2, settings, accent, fg, opacity);
        rx -= 24.0;

        if settings.show_speed_in_pill && state.hardware.net_down_kbps >= 1.0 {
            let spd = if state.hardware.net_down_kbps >= 1024.0 {
                format!("{:.1}M", state.hardware.net_down_kbps / 1024.0)
            } else {
                format!("{:.0}K", state.hardware.net_down_kbps)
            };
            if let (Ok(fmt), Ok(s_br)) = (
                self.text_format(&settings.font_family, 10.2 * settings.text_scale, true, 2),
                self.brush(accent, opacity * 0.92),
            ) {
                self.draw_text(
                    &spd,
                    D2D_RECT_F { left: rx - 42.0, top: rect.top, right: rx - 2.0, bottom: rect.bottom },
                    &fmt,
                    &s_br,
                );
                rx -= 40.0;
            }
        }

        if settings.do_not_disturb_indicator && state.dnd.enabled {
            if let (Ok(br), Ok(fmt)) = (
                self.brush(sec, opacity * 0.9),
                self.text_format(&settings.font_family, 9.8, true, 1),
            ) {
                self.draw_text(
                    "DND",
                    D2D_RECT_F { left: rx - 26.0, top: rect.top, right: rx, bottom: rect.bottom },
                    &fmt,
                    &br,
                );
                rx -= 28.0;
            }
        }

        // Periodic blinking pill eyes every 9s (~0.9s window) or clean Clock/Date
        let blink_phase = time_sec % 9.0;
        let show_eyes = blink_phase > 8.15;
        if show_eyes {
            let cx = (rect.left + 30.0 + rx) * 0.5;
            let eye_h = if blink_phase > 8.55 && blink_phase < 8.70 { 1.8 } else { 7.5 };
            if let Ok(ebr) = self.brush(fg, opacity * 0.96) {
                for dx in [-5.5f32, 5.5] {
                    self.render_target.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: cx + dx - 2.2,
                                top: cy - eye_h * 0.5,
                                right: cx + dx + 2.2,
                                bottom: cy + eye_h * 0.5,
                            },
                            radiusX: 2.0,
                            radiusY: 2.0,
                        },
                        &ebr,
                    );
                }
            }
        } else if let (Ok(fmt), Ok(fg_br)) = (
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, true, 1),
            self.brush(fg, opacity),
        ) {
            let text_rc = D2D_RECT_F {
                left: rect.left + 30.0,
                top: rect.top,
                right: (rx - 4.0).max(rect.left + 84.0),
                bottom: rect.bottom,
            };
            self.draw_text(&display, text_rc, &fmt, &fg_br);
        }
    }

    #[allow(dead_code, clippy::too_many_arguments)]
    unsafe fn draw_idle_dashboard(
        &mut self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        active_tab: usize,
        settings: &Settings,
        opacity: f32,
        _now: Instant,
    ) {
        let tab = active_tab % 4;

        // Top tab bar (Overview | Calendar | Hardware | Timer)
        let labels = ["Overview", "Calendar", "System", "Timer"];
        let tab_w = (rect.right - rect.left - 36.0) / 4.0;
        for (i, lbl) in labels.iter().enumerate() {
            let trc = D2D_RECT_F {
                left: rect.left + 18.0 + (i as f32) * tab_w,
                top: rect.top + 10.0,
                right: rect.left + 18.0 + ((i + 1) as f32) * tab_w - 4.0,
                bottom: rect.top + 32.0,
            };
            self.hit_targets.push(HitTarget {
                rect: trc,
                action: HitAction::SelectTab(i),
            });
            if i == tab {
                if let Ok(pill_br) = self.brush(accent, 0.20 * opacity) {
                    self.render_target.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: trc,
                            radiusX: 7.0,
                            radiusY: 7.0,
                        },
                        &pill_br,
                    );
                }
            }
            if let (Ok(fmt), Ok(br)) = (
                self.text_format(&settings.font_family, 11.0 * settings.text_scale, i == tab, 1),
                self.brush(if i == tab { fg } else { sec }, opacity),
            ) {
                self.draw_text(lbl, trc, &fmt, &br);
            }
        }

        let body = D2D_RECT_F {
            left: rect.left + 20.0,
            top: rect.top + 42.0,
            right: rect.right - 20.0,
            bottom: rect.bottom - 14.0,
        };

        match tab {
            0 => {
                // Overview card: clock + date + battery + Control Center button
                let local = local_system_time();
                let time_str = format_clock(&local, settings);
                let date_str = format!(
                    "{}, {} {:02}",
                    long_weekday(local.wDayOfWeek),
                    long_month(local.wMonth),
                    local.wDay
                );
                if let (Ok(t_fmt), Ok(s_fmt), Ok(fg_br), Ok(sec_br)) = (
                    self.text_format(&settings.font_family, 30.0 * settings.text_scale, true, 0),
                    self.text_format(&settings.font_family, 12.5 * settings.text_scale, false, 0),
                    self.brush(fg, opacity),
                    self.brush(sec, opacity),
                ) {
                    self.draw_text(
                        &time_str,
                        D2D_RECT_F {
                            left: body.left,
                            top: body.top + 6.0,
                            right: body.right - 130.0,
                            bottom: body.top + 46.0,
                        },
                        &t_fmt,
                        &fg_br,
                    );
                    self.draw_text(
                        &date_str,
                        D2D_RECT_F {
                            left: body.left,
                            top: body.top + 48.0,
                            right: body.right - 130.0,
                            bottom: body.top + 68.0,
                        },
                        &s_fmt,
                        &sec_br,
                    );
                    let bat_txt = format!(
                        "Battery {}%{}   Vol {}%",
                        state.battery.percent,
                        if state.battery.charging { " (Charging)" } else { "" },
                        (state.volume.level * 100.0).round() as i32
                    );
                    self.draw_text(
                        &bat_txt,
                        D2D_RECT_F {
                            left: body.left,
                            top: body.top + 76.0,
                            right: body.right - 130.0,
                            bottom: body.top + 96.0,
                        },
                        &s_fmt,
                        &sec_br,
                    );
                }

                // Tactile rounded-rectangle button: Control Center
                let btn_rc = D2D_RECT_F {
                    left: body.right - 118.0,
                    top: body.top + 26.0,
                    right: body.right,
                    bottom: body.top + 64.0,
                };
                self.hit_targets.push(HitTarget {
                    rect: btn_rc,
                    action: HitAction::OpenControl,
                });
                if let (Ok(bg_br), Ok(bd_br), Ok(fmt), Ok(fg_br)) = (
                    self.brush(accent, 0.22 * opacity),
                    self.brush(accent, 0.65 * opacity),
                    self.text_format(&settings.font_family, 11.5, true, 1),
                    self.brush(fg, opacity),
                ) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: btn_rc,
                        radiusX: 10.0,
                        radiusY: 10.0,
                    };
                    self.render_target.FillRoundedRectangle(&rr, &bg_br);
                    self.render_target.DrawRoundedRectangle(&rr, &bd_br, 1.0, None);
                    self.draw_text("Control Center", btn_rc, &fmt, &fg_br);
                }
            }
            1 => {
                // Mini Calendar grid
                let today = local_system_time();
                let month_title = format!("{} {}", long_month(today.wMonth), today.wYear);
                if let (Ok(fmt), Ok(fg_br)) = (
                    self.text_format(&settings.font_family, 12.5, true, 0),
                    self.brush(fg, opacity),
                ) {
                    self.draw_text(
                        &month_title,
                        D2D_RECT_F {
                            left: body.left,
                            top: body.top,
                            right: body.right,
                            bottom: body.top + 18.0,
                        },
                        &fmt,
                        &fg_br,
                    );
                }
                let col_w = (body.right - body.left) / 7.0;
                let days = ["M", "T", "W", "T", "F", "S", "S"];
                if let (Ok(h_fmt), Ok(sec_br), Ok(fg_br), Ok(acc_br)) = (
                    self.text_format(&settings.font_family, 10.0, true, 1),
                    self.brush(sec, opacity),
                    self.brush(fg, opacity),
                    self.brush(accent, 0.85 * opacity),
                ) {
                    for (c, d) in days.iter().enumerate() {
                        let rc = D2D_RECT_F {
                            left: body.left + (c as f32) * col_w,
                            top: body.top + 20.0,
                            right: body.left + ((c + 1) as f32) * col_w,
                            bottom: body.top + 34.0,
                        };
                        self.draw_text(d, rc, &h_fmt, &sec_br);
                    }
                    let first_sun_dow = ((today.wDayOfWeek as i32 - ((today.wDay as i32 - 1) % 7)) + 7) % 7;
                    let offset = (first_sun_dow + 6) % 7;
                    let days_in_month = days_in_month_count(today.wYear as i32, today.wMonth as u32);
                    for day in 1..=days_in_month {
                        let slot = offset + (day as i32) - 1;
                        let row = slot / 7;
                        let col = slot % 7;
                        if row >= 6 {
                            break;
                        }
                        let rc = D2D_RECT_F {
                            left: body.left + (col as f32) * col_w,
                            top: body.top + 35.0 + (row as f32) * 14.5,
                            right: body.left + ((col + 1) as f32) * col_w,
                            bottom: body.top + 49.0 + (row as f32) * 14.5,
                        };
                        if day == today.wDay as u32 {
                            self.render_target.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        left: rc.left + 8.0,
                                        top: rc.top,
                                        right: rc.right - 8.0,
                                        bottom: rc.bottom,
                                    },
                                    radiusX: 5.0,
                                    radiusY: 5.0,
                                },
                                &acc_br,
                            );
                        }
                        let txt = day.to_string();
                        self.draw_text(&txt, rc, &h_fmt, &fg_br);
                    }
                }
            }
            2 => {
                // Hardware Telemetry
                let rows = [
                    ("CPU Load", state.hardware.cpu_percent / 100.0, format!("{:.0}%", state.hardware.cpu_percent)),
                    (
                        "Memory",
                        state.hardware.ram_percent / 100.0,
                        format!("{:.1} / {:.0} GB", state.hardware.ram_used_gb, state.hardware.ram_total_gb),
                    ),
                    (
                        "Net Down",
                        (state.hardware.net_down_kbps / 5000.0).clamp(0.0, 1.0),
                        format_rate(state.hardware.net_down_kbps),
                    ),
                    (
                        "Net Up",
                        (state.hardware.net_up_kbps / 2500.0).clamp(0.0, 1.0),
                        format_rate(state.hardware.net_up_kbps),
                    ),
                ];
                for (idx, (label, ratio, val)) in rows.iter().enumerate() {
                    let y = body.top + 4.0 + (idx as f32) * 26.0;
                    if let (Ok(l_fmt), Ok(v_fmt), Ok(fg_br), Ok(sec_br), Ok(track_br), Ok(fill_br)) = (
                        self.text_format(&settings.font_family, 11.5, false, 0),
                        self.text_format(&settings.font_family, 11.5, true, 2),
                        self.brush(fg, opacity),
                        self.brush(sec, opacity),
                        self.brush(sec, 0.22 * opacity),
                        self.brush(accent, 0.9 * opacity),
                    ) {
                        self.draw_text(
                            label,
                            D2D_RECT_F {
                                left: body.left,
                                top: y,
                                right: body.left + 84.0,
                                bottom: y + 18.0,
                            },
                            &l_fmt,
                            &sec_br,
                        );
                        self.draw_text(
                            val,
                            D2D_RECT_F {
                                left: body.right - 98.0,
                                top: y,
                                right: body.right,
                                bottom: y + 18.0,
                            },
                            &v_fmt,
                            &fg_br,
                        );
                        let bar_left = body.left + 90.0;
                        let bar_right = body.right - 106.0;
                        let bar_rc = D2D_RECT_F {
                            left: bar_left,
                            top: y + 6.0,
                            right: bar_right,
                            bottom: y + 12.0,
                        };
                        self.render_target.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: bar_rc,
                                radiusX: 3.0,
                                radiusY: 3.0,
                            },
                            &track_br,
                        );
                        let fill_w = (bar_right - bar_left) * ratio.clamp(0.0, 1.0);
                        if fill_w > 2.0 {
                            self.render_target.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: D2D_RECT_F {
                                        right: bar_left + fill_w,
                                        ..bar_rc
                                    },
                                    radiusX: 3.0,
                                    radiusY: 3.0,
                                },
                                &fill_br,
                            );
                        }
                    }
                }
            }
            _ => {
                // Focus Timer Tab
                let presets = [(300u32, "5m Focus"), (900u32, "15m Sprint"), (1500u32, "25m Deep")];
                let bw = (body.right - body.left - 16.0) / 3.0;
                for (i, (secs, lbl)) in presets.iter().enumerate() {
                    let brc = D2D_RECT_F {
                        left: body.left + (i as f32) * (bw + 8.0),
                        top: body.top + 10.0,
                        right: body.left + (i as f32) * (bw + 8.0) + bw,
                        bottom: body.top + 48.0,
                    };
                    self.hit_targets.push(HitTarget {
                        rect: brc,
                        action: HitAction::TimerPreset(*secs),
                    });
                    if let (Ok(bg_br), Ok(bd_br), Ok(fmt), Ok(fg_br)) = (
                        self.brush(accent, 0.16 * opacity),
                        self.brush(accent, 0.45 * opacity),
                        self.text_format(&settings.font_family, 12.0, true, 1),
                        self.brush(fg, opacity),
                    ) {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: brc,
                            radiusX: 10.0,
                            radiusY: 10.0,
                        };
                        self.render_target.FillRoundedRectangle(&rr, &bg_br);
                        self.render_target.DrawRoundedRectangle(&rr, &bd_br, 1.0, None);
                        self.draw_text(lbl, brc, &fmt, &fg_br);
                    }
                }
                if state.timer.running {
                    let rem = state.timer.remaining_sec.ceil() as u32;
                    let status = format!("{:02}:{:02}", rem / 60, rem % 60);
                    let pause_rc = D2D_RECT_F {
                        left: body.left + 130.0,
                        top: body.top + 64.0,
                        right: body.left + 216.0,
                        bottom: body.top + 96.0,
                    };
                    let stop_rc = D2D_RECT_F {
                        left: body.left + 226.0,
                        top: body.top + 64.0,
                        right: body.right,
                        bottom: body.top + 96.0,
                    };
                    self.hit_targets.push(HitTarget {
                        rect: pause_rc,
                        action: HitAction::TimerTogglePause,
                    });
                    self.hit_targets.push(HitTarget {
                        rect: stop_rc,
                        action: HitAction::TimerStop,
                    });
                    if let (Ok(t_fmt), Ok(b_fmt), Ok(fg_br), Ok(bg_br)) = (
                        self.text_format(&settings.font_family, 18.0, true, 0),
                        self.text_format(&settings.font_family, 11.5, true, 1),
                        self.brush(fg, opacity),
                        self.brush(accent, 0.2 * opacity),
                    ) {
                        self.draw_text(
                            &status,
                            D2D_RECT_F {
                                left: body.left,
                                top: body.top + 64.0,
                                right: body.left + 120.0,
                                bottom: body.top + 96.0,
                            },
                            &t_fmt,
                            &fg_br,
                        );
                        self.render_target.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: pause_rc,
                                radiusX: 8.0,
                                radiusY: 8.0,
                            },
                            &bg_br,
                        );
                        self.render_target.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: stop_rc,
                                radiusX: 8.0,
                                radiusY: 8.0,
                            },
                            &bg_br,
                        );
                        self.draw_text(
                            if state.timer.paused { "Resume" } else { "Pause" },
                            pause_rc,
                            &b_fmt,
                            &fg_br,
                        );
                        self.draw_text("Reset", stop_rc, &b_fmt, &fg_br);
                    }
                } else if let (Ok(fmt), Ok(sec_br)) = (
                    self.text_format(&settings.font_family, 12.0, false, 1),
                    self.brush(sec, opacity),
                ) {
                    self.draw_text(
                        "Select a preset to start a countdown",
                        D2D_RECT_F {
                            left: body.left,
                            top: body.top + 66.0,
                            right: body.right,
                            bottom: body.bottom,
                        },
                        &fmt,
                        &sec_br,
                    );
                }
            }
        }
    }

    unsafe fn draw_media_pill(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
        time_sec: f64,
    ) {
        let cy = (rect.top + rect.bottom) * 0.5;
        let art_sz = (rect.bottom - rect.top - 10.0).clamp(18.0, 26.0);
        let art_rc = D2D_RECT_F {
            left: rect.left + 12.0,
            top: cy - art_sz * 0.5,
            right: rect.left + 12.0 + art_sz,
            bottom: cy + art_sz * 0.5,
        };
        if let Some(ref bmp) = self.cached_art_bitmap {
            self.render_target.DrawBitmap(
                bmp,
                Some(&art_rc),
                opacity,
                windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        } else if let Ok(br) = self.brush(accent, 0.35 * opacity) {
            self.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: art_rc,
                    radiusX: 6.0,
                    radiusY: 6.0,
                },
                &br,
            );
        }

        let rx_after_dots =
            self.draw_resting_privacy_dots(cy, rect.right - 14.0, state, settings, opacity, time_sec);
        let spec_right = if rx_after_dots < rect.right - 15.0 {
            rx_after_dots - 2.0
        } else {
            rect.right - 10.0
        };
        let spec_w = 50.0;
        let title_rc = D2D_RECT_F {
            left: art_rc.right + 10.0,
            top: rect.top,
            right: spec_right - spec_w - 8.0,
            bottom: rect.bottom,
        };
        let label = if settings.media_pill_clock {
            let t = format_clock(&local_system_time(), settings);
            format!("{}  -  {}", state.media.title, t)
        } else if state.media.title.is_empty() {
            "Media Playing".to_string()
        } else {
            state.media.title.clone()
        };

        if let (Ok(fmt), Ok(fg_br)) = (
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, true, 0),
            self.brush(fg, opacity),
        ) {
            self.draw_text(&label, title_rc, &fmt, &fg_br);
        } else if let Ok(sec_br) = self.brush(sec, opacity) {
            let _ = sec_br;
        }

        self.draw_spectrum(
            D2D_RECT_F {
                left: spec_right - spec_w,
                top: cy - 9.0,
                right: spec_right,
                bottom: cy + 9.0,
            },
            &state.spectrum_bands,
            state.media.is_playing,
            settings.spectrum_style,
            accent,
            opacity,
            time_sec,
        );
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_media_expanded(
        &mut self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        hovered_btn: Option<usize>,
        _active_tab: usize,
        settings: &Settings,
        opacity: f32,
        time_sec: f64,
    ) {
        // Album Art
        let art_rc = D2D_RECT_F {
            left: rect.left + 22.0,
            top: rect.top + 20.0,
            right: rect.left + 86.0,
            bottom: rect.top + 84.0,
        };
        if let Some(ref bmp) = self.cached_art_bitmap {
            self.render_target.DrawBitmap(
                bmp,
                Some(&art_rc),
                opacity,
                windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        } else if let Ok(br) = self.brush(accent, 0.25 * opacity) {
            self.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: art_rc,
                    radiusX: 12.0,
                    radiusY: 12.0,
                },
                &br,
            );
        }

        // Track Title & Artist
        if let (Ok(t_fmt), Ok(a_fmt), Ok(fg_br), Ok(sec_br)) = (
            self.text_format(&settings.font_family, 15.0 * settings.text_scale, true, 0),
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, false, 0),
            self.brush(fg, opacity),
            self.brush(sec, opacity),
        ) {
            let title = if state.media.title.is_empty() {
                "No Track Metadata"
            } else {
                &state.media.title
            };
            let artist = if state.media.artist.is_empty() {
                &state.media.source_name
            } else {
                &state.media.artist
            };
            self.draw_text(
                title,
                D2D_RECT_F {
                    left: art_rc.right + 14.0,
                    top: rect.top + 22.0,
                    right: rect.right - 76.0,
                    bottom: rect.top + 46.0,
                },
                &t_fmt,
                &fg_br,
            );
            self.draw_text(
                artist,
                D2D_RECT_F {
                    left: art_rc.right + 14.0,
                    top: rect.top + 46.0,
                    right: rect.right - 76.0,
                    bottom: rect.top + 68.0,
                },
                &a_fmt,
                &sec_br,
            );
        }

        // Spectrum on top right
        self.draw_spectrum(
            D2D_RECT_F {
                left: rect.right - 70.0,
                top: rect.top + 28.0,
                right: rect.right - 20.0,
                bottom: rect.top + 54.0,
            },
            &state.spectrum_bands,
            state.media.is_playing,
            settings.spectrum_style,
            accent,
            opacity,
            time_sec,
        );

        // Progress Scrubber + Time labels
        let dur = state.media.duration_sec.max(1.0);
        let pos = state.media.position_sec.clamp(0.0, dur);
        let ratio = (pos / dur) as f32;
        if settings.synced_lyrics_enabled && !state.active_lyric.is_empty() {
            if let (Ok(lf), Ok(lbr)) = (
                self.text_format(&settings.font_family, 10.6, true, 1),
                self.brush(accent, 0.96 * opacity),
            ) {
                self.draw_text(
                    &state.active_lyric,
                    D2D_RECT_F {
                        left: rect.left + 20.0,
                        top: rect.top + 86.0,
                        right: rect.right - 20.0,
                        bottom: rect.top + 102.0,
                    },
                    &lf,
                    &lbr,
                );
            }
        }

        let scrub_rc = D2D_RECT_F {
            left: rect.left + 68.0,
            top: rect.top + 106.0,
            right: rect.right - 68.0,
            bottom: rect.top + 118.0,
        };
        self.last_scrubber_rect = Some(scrub_rc);
        self.hit_targets.push(HitTarget {
            rect: D2D_RECT_F {
                top: scrub_rc.top - 8.0,
                bottom: scrub_rc.bottom + 8.0,
                ..scrub_rc
            },
            action: HitAction::MediaScrub,
        });

        self.draw_progress_bar(
            scrub_rc,
            ratio,
            settings.progress_style,
            accent,
            sec,
            opacity,
            time_sec,
        );

        if let (Ok(tm_fmt), Ok(sec_br)) = (
            self.text_format(&settings.font_family, 10.5, false, 1),
            self.brush(sec, opacity),
        ) {
            self.draw_text(
                &format_mmss(pos as u32),
                D2D_RECT_F {
                    left: rect.left + 18.0,
                    top: rect.top + 102.0,
                    right: rect.left + 64.0,
                    bottom: rect.top + 122.0,
                },
                &tm_fmt,
                &sec_br,
            );
            self.draw_text(
                &format_mmss(dur as u32),
                D2D_RECT_F {
                    left: rect.right - 64.0,
                    top: rect.top + 102.0,
                    right: rect.right - 18.0,
                    bottom: rect.top + 122.0,
                },
                &tm_fmt,
                &sec_br,
            );
        }

        // Source Dock (left bottom)
        for (idx, src) in state.media_sources.iter().take(3).enumerate() {
            let s_rc = D2D_RECT_F {
                left: rect.left + 20.0 + (idx as f32) * 30.0,
                top: rect.top + 136.0,
                right: rect.left + 46.0 + (idx as f32) * 30.0,
                bottom: rect.top + 162.0,
            };
            self.hit_targets.push(HitTarget {
                rect: s_rc,
                action: HitAction::SelectSource(idx),
            });
            let active_src = src.aumid == state.media.source_aumid;
            if let (Ok(bg_br), Ok(fmt), Ok(fg_br)) = (
                self.brush(if active_src { accent } else { sec }, if active_src { 0.35 } else { 0.16 } * opacity),
                self.text_format(&settings.font_family, 10.0, true, 1),
                self.brush(fg, opacity),
            ) {
                self.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: s_rc,
                        radiusX: 7.0,
                        radiusY: 7.0,
                    },
                    &bg_br,
                );
                let abbr: String = src.display_name.chars().take(2).collect();
                self.draw_text(&abbr.to_uppercase(), s_rc, &fmt, &fg_br);
            }
        }

        // Transport controls (Prev / Play-Pause / Next)
        let cx = (rect.left + rect.right) * 0.5 + if settings.inline_media_volume { 6.0 } else { 24.0 };
        let cy = rect.top + 148.0;
        let controls = [
            (cx - 56.0, 16.0, HitAction::MediaPrev, "<<"),
            (
                cx,
                21.0,
                HitAction::MediaTogglePlay,
                if state.media.is_playing { "||" } else { ">" },
            ),
            (cx + 56.0, 16.0, HitAction::MediaNext, ">>"),
        ];
        for (idx, (bx, radius, action, glyph)) in controls.iter().enumerate() {
            let brc = D2D_RECT_F {
                left: bx - radius,
                top: cy - radius,
                right: bx + radius,
                bottom: cy + radius,
            };
            self.hit_targets.push(HitTarget {
                rect: brc,
                action: *action,
            });
            let is_hov = hovered_btn == Some(idx);
            let bg_alpha = if idx == 1 {
                if is_hov { 0.42 } else { 0.28 }
            } else if is_hov {
                0.24
            } else {
                0.12
            };
            if let (Ok(bg_br), Ok(fmt), Ok(fg_br)) = (
                self.brush(if idx == 1 { accent } else { fg }, bg_alpha * opacity),
                self.text_format(&settings.font_family, if idx == 1 { 15.0 } else { 12.0 }, true, 1),
                self.brush(fg, opacity),
            ) {
                self.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: brc,
                        radiusX: if idx == 1 { 11.0 } else { 9.0 },
                        radiusY: if idx == 1 { 11.0 } else { 9.0 },
                    },
                    &bg_br,
                );
                self.draw_text(glyph, brc, &fmt, &fg_br);
            }
        }

        // Inline Volume Control in Media Island (bottom right)
        if settings.inline_media_volume {
            let vol_pct = (state.volume.level * 100.0).round() as u8;
            let minus_rc = D2D_RECT_F {
                left: rect.right - 98.0,
                top: rect.top + 136.0,
                right: rect.right - 74.0,
                bottom: rect.top + 160.0,
            };
            let plus_rc = D2D_RECT_F {
                left: rect.right - 40.0,
                top: rect.top + 136.0,
                right: rect.right - 16.0,
                bottom: rect.top + 160.0,
            };
            let pct_rc = D2D_RECT_F {
                left: rect.right - 74.0,
                top: rect.top + 136.0,
                right: rect.right - 40.0,
                bottom: rect.top + 160.0,
            };
            self.hit_targets.push(HitTarget { rect: minus_rc, action: HitAction::MediaVolDelta(-0.08) });
            self.hit_targets.push(HitTarget { rect: plus_rc, action: HitAction::MediaVolDelta(0.08) });
            if let (Ok(bg), Ok(fmt), Ok(fg_br), Ok(s_br)) = (
                self.brush(fg, 0.12 * opacity),
                self.text_format(&settings.font_family, 10.5, true, 1),
                self.brush(fg, opacity),
                self.brush(sec, opacity),
            ) {
                self.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: minus_rc, radiusX: 7.0, radiusY: 7.0 }, &bg);
                self.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: plus_rc, radiusX: 7.0, radiusY: 7.0 }, &bg);
                self.draw_text("-", minus_rc, &fmt, &fg_br);
                self.draw_text(&format!("{vol_pct}%"), pct_rc, &fmt, &s_br);
                self.draw_text("+", plus_rc, &fmt, &fg_br);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_spectrum(
        &self,
        rect: D2D_RECT_F,
        bands: &[f32; SPECTRUM_BANDS],
        playing: bool,
        style: SpectrumStyle,
        accent: RgbaColor,
        opacity: f32,
        time_sec: f64,
    ) {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let cy = (rect.top + rect.bottom) * 0.5;
        let cx = (rect.left + rect.right) * 0.5;

        match style {
            SpectrumStyle::Bars | SpectrumStyle::Led => {
                let count = 6usize;
                let step = w / count as f32;
                let bar_w = (step * 0.55).max(2.2);
                if let Ok(br) = self.brush(accent, opacity) {
                    for i in 0..count {
                        let sample = bands[(i * 3) % SPECTRUM_BANDS];
                        let fallback = if playing {
                            0.25 + 0.45 * ((time_sec as f32 * 5.2 + i as f32 * 0.9).sin() * 0.5 + 0.5)
                        } else {
                            0.18
                        };
                        let amp = sample.max(fallback * 0.6).clamp(0.15, 1.0);
                        let bh = (h * amp).max(3.5);
                        let x = rect.left + (i as f32) * step + (step - bar_w) * 0.5;
                        self.render_target.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: x,
                                    top: cy - bh * 0.5,
                                    right: x + bar_w,
                                    bottom: cy + bh * 0.5,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            },
                            &br,
                        );
                    }
                }
            }
            SpectrumStyle::Orb | SpectrumStyle::Plasma => {
                let energy: f32 = bands.iter().take(8).sum::<f32>() / 8.0;
                let r = 4.0 + energy.clamp(0.0, 1.0) * (h * 0.4);
                if let (Ok(outer), Ok(core)) = (
                    self.brush(accent, 0.28 * opacity),
                    self.brush(accent, 0.95 * opacity),
                ) {
                    self.render_target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: r * 1.45,
                            radiusY: r * 1.45,
                        },
                        &outer,
                    );
                    self.render_target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: r * 0.8,
                            radiusY: r * 0.8,
                        },
                        &core,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn draw_progress_bar(
        &self,
        rect: D2D_RECT_F,
        ratio: f32,
        style: ProgressStyle,
        accent: RgbaColor,
        sec: RgbaColor,
        opacity: f32,
        time_sec: f64,
    ) {
        let cy = (rect.top + rect.bottom) * 0.5;
        let thickness = match style {
            ProgressStyle::Bar => 6.0,
            ProgressStyle::Wavy | ProgressStyle::Squiggle => 3.5,
            ProgressStyle::Slim => 3.0,
        };
        let track_rc = D2D_RECT_F {
            left: rect.left,
            top: cy - thickness * 0.5,
            right: rect.right,
            bottom: cy + thickness * 0.5,
        };
        if let (Ok(t_br), Ok(f_br)) = (self.brush(sec, 0.28 * opacity), self.brush(accent, opacity)) {
            self.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: track_rc,
                    radiusX: thickness * 0.5,
                    radiusY: thickness * 0.5,
                },
                &t_br,
            );
            let fill_w = (rect.right - rect.left) * ratio.clamp(0.0, 1.0);
            if matches!(style, ProgressStyle::Wavy | ProgressStyle::Squiggle) && fill_w > 8.0 {
                let segs = (fill_w / 5.0).max(2.0) as usize;
                let mut prev = D2D_POINT_2F { x: rect.left, y: cy };
                for s in 1..=segs {
                    let t = s as f32 / segs as f32;
                    let x = rect.left + fill_w * t;
                    let y = cy + (t * 24.0 + time_sec as f32 * 5.0).sin() * 2.1;
                    let next = D2D_POINT_2F { x, y };
                    self.render_target.DrawLine(prev, next, &f_br, 2.2, None);
                    prev = next;
                }
            } else if fill_w > 2.0 {
                self.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            right: rect.left + fill_w,
                            ..track_rc
                        },
                        radiusX: thickness * 0.5,
                        radiusY: thickness * 0.5,
                    },
                    &f_br,
                );
            }
        }
    }

    unsafe fn draw_hud_bar(
        &self,
        rect: D2D_RECT_F,
        title: &str,
        value_label: &str,
        ratio: f32,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        if let (Ok(l_fmt), Ok(v_fmt), Ok(fg_br), Ok(t_br), Ok(f_br)) = (
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, true, 0),
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, true, 2),
            self.brush(fg, opacity),
            self.brush(sec, 0.28 * opacity),
            self.brush(accent, opacity),
        ) {
            self.draw_text(
                title,
                D2D_RECT_F {
                    left: rect.left + 16.0,
                    top: rect.top,
                    right: rect.left + 102.0,
                    bottom: rect.bottom,
                },
                &l_fmt,
                &fg_br,
            );
            let bar_left = rect.left + 104.0;
            let bar_right = rect.right - 64.0;
            let cy = (rect.top + rect.bottom) * 0.5;
            let bar_rc = D2D_RECT_F {
                left: bar_left,
                top: cy - 3.0,
                right: bar_right,
                bottom: cy + 3.0,
            };
            self.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: bar_rc,
                    radiusX: 3.0,
                    radiusY: 3.0,
                },
                &t_br,
            );
            let fw = (bar_right - bar_left) * ratio.clamp(0.0, 1.0);
            if fw > 2.0 {
                self.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            right: bar_left + fw,
                            ..bar_rc
                        },
                        radiusX: 3.0,
                        radiusY: 3.0,
                    },
                    &f_br,
                );
            }
            self.draw_text(
                value_label,
                D2D_RECT_F {
                    left: rect.right - 58.0,
                    top: rect.top,
                    right: rect.right - 16.0,
                    bottom: rect.bottom,
                },
                &v_fmt,
                &fg_br,
            );
        }
    }

    unsafe fn draw_volume(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let lbl = if state.volume.muted { "Muted" } else { "Volume" };
        let pct = format!("{}%", (state.volume.level * 100.0).round() as i32);
        let r = if state.volume.muted { 0.0 } else { state.volume.level };
        self.draw_hud_bar(rect, lbl, &pct, r, fg, sec, accent, settings, opacity);
    }

    unsafe fn draw_brightness(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let pct = format!("{}%", state.brightness.level);
        self.draw_hud_bar(
            rect,
            "Brightness",
            &pct,
            state.brightness.level as f32 / 100.0,
            fg,
            sec,
            accent,
            settings,
            opacity,
        );
    }

    unsafe fn draw_battery(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let lbl = if state.battery.charging {
            "Charging"
        } else if state.battery.saver {
            "Battery Saver"
        } else {
            "Battery"
        };
        let pct = format!("{}%", state.battery.percent);
        self.draw_hud_bar(
            rect,
            lbl,
            &pct,
            state.battery.percent as f32 / 100.0,
            fg,
            sec,
            accent,
            settings,
            opacity,
        );
    }

    unsafe fn draw_bluetooth(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let status = if let Some(bat) = state.bluetooth.battery_percent {
            if settings.bluetooth_show_battery {
                format!("Connected  {}%", bat)
            } else {
                "Connected".to_string()
            }
        } else if state.bluetooth.connected {
            "Connected".to_string()
        } else {
            "Disconnected".to_string()
        };
        self.draw_two_col(rect, &state.bluetooth.device_name, &status, fg, sec, accent, settings, opacity);
    }

    unsafe fn draw_capslock(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        if let (Ok(fmt), Ok(fg_br), Ok(acc_br)) = (
            self.text_format(&settings.font_family, 12.5 * settings.text_scale, true, 1),
            self.brush(fg, opacity),
            self.brush(accent, 0.25 * opacity),
        ) {
            self.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: rect.left + 14.0,
                        top: rect.top + 8.0,
                        right: rect.left + 38.0,
                        bottom: rect.bottom - 8.0,
                    },
                    radiusX: 6.0,
                    radiusY: 6.0,
                },
                &acc_br,
            );
            self.draw_text(&state.caps_lock.label, rect, &fmt, &fg_br);
        }
    }

    unsafe fn draw_parked_shelf(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let ok_col = RgbaColor::new(0.20, 0.83, 0.60, 1.0);
        self.draw_two_col(
            rect,
            &state.parked_shelf.label,
            &state.parked_shelf.stack,
            ok_col,
            sec,
            accent,
            settings,
            opacity,
        );
        let _ = fg;
    }

    unsafe fn draw_clipboard(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        self.draw_two_col(
            rect,
            &format!("Copied ({})", state.clipboard.kind_label),
            &state.clipboard.preview,
            fg,
            sec,
            accent,
            settings,
            opacity,
        );
    }

    unsafe fn draw_notification(
        &mut self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let icon_rc = D2D_RECT_F {
            left: rect.left + 14.0,
            top: rect.top + 14.0,
            right: rect.left + 44.0,
            bottom: rect.top + 44.0,
        };
        if let (Ok(ib), Ok(bd), Ok(bf), Ok(abr)) = (
            self.brush(accent, 0.22 * opacity),
            self.brush(accent, 0.55 * opacity),
            self.text_format(&settings.font_family, 11.0, true, 1),
            self.brush(accent, opacity),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect: icon_rc, radiusX: 8.0, radiusY: 8.0 };
            self.render_target.FillRoundedRectangle(&rr, &ib);
            self.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
            let abbr: String = state.notification.app_name.chars().take(2).collect::<String>().to_uppercase();
            self.draw_text(&abbr, icon_rc, &bf, &abr);
        }

        let dis_rc = D2D_RECT_F {
            left: rect.right - 74.0,
            top: rect.top + 18.0,
            right: rect.right - 14.0,
            bottom: rect.top + 42.0,
        };
        self.hit_targets.push(HitTarget {
            rect: dis_rc,
            action: HitAction::DismissActiveToast,
        });
        if let (Ok(dbg), Ok(dbd), Ok(df), Ok(fgb)) = (
            self.brush(accent, 0.16 * opacity),
            self.brush(accent, 0.42 * opacity),
            self.text_format(&settings.font_family, 10.5, true, 1),
            self.brush(fg, opacity),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect: dis_rc, radiusX: 7.0, radiusY: 7.0 };
            self.render_target.FillRoundedRectangle(&rr, &dbg);
            self.render_target.DrawRoundedRectangle(&rr, &dbd, 1.0, None);
            self.draw_text("Dismiss", dis_rc, &df, &fgb);
        }

        let tx_l = icon_rc.right + 12.0;
        let tx_r = dis_rc.left - 10.0;
        if let (Ok(af), Ok(tf), Ok(bf), Ok(abr), Ok(fgb), Ok(secb)) = (
            self.text_format(&settings.font_family, 10.5, true, 0),
            self.text_format(&settings.font_family, 12.5, true, 0),
            self.text_format(&settings.font_family, 11.0, false, 0),
            self.brush(accent, opacity),
            self.brush(fg, opacity),
            self.brush(sec, opacity),
        ) {
            self.draw_text(
                &state.notification.app_name,
                D2D_RECT_F { left: tx_l, top: rect.top + 8.0, right: tx_r, bottom: rect.top + 22.0 },
                &af,
                &abr,
            );
            let headline = if state.notification.title.is_empty() {
                "New Alert"
            } else {
                &state.notification.title
            };
            self.draw_text(
                headline,
                D2D_RECT_F { left: tx_l, top: rect.top + 22.0, right: tx_r, bottom: rect.top + 40.0 },
                &tf,
                &fgb,
            );
            self.draw_text(
                &state.notification.body,
                D2D_RECT_F { left: tx_l, top: rect.top + 40.0, right: tx_r, bottom: rect.bottom - 6.0 },
                &bf,
                &secb,
            );
        }
    }

    unsafe fn draw_dnd(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let msg = if state.dnd.enabled {
            "Focus On"
        } else {
            "Focus Off"
        };
        self.draw_two_col(rect, "Do Not Disturb", msg, fg, fg, accent, settings, opacity);
    }

    unsafe fn draw_timer(
        &self,
        rect: D2D_RECT_F,
        state: &SharedState,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        let rem = state.timer.remaining_sec.ceil() as u32;
        let time_str = if state.timer.running {
            format!("{:02}:{:02}", rem / 60, rem % 60)
        } else {
            "Done".to_string()
        };
        self.draw_two_col(rect, &state.timer.label, &time_str, fg, sec, accent, settings, opacity);
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_two_col(
        &self,
        rect: D2D_RECT_F,
        left: &str,
        right: &str,
        fg: RgbaColor,
        sec: RgbaColor,
        accent: RgbaColor,
        settings: &Settings,
        opacity: f32,
    ) {
        if let (Ok(l_fmt), Ok(r_fmt), Ok(fg_br), Ok(sec_br), Ok(dot_br)) = (
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, true, 0),
            self.text_format(&settings.font_family, 12.0 * settings.text_scale, false, 2),
            self.brush(fg, opacity),
            self.brush(sec, opacity),
            self.brush(accent, opacity),
        ) {
            let cy = (rect.top + rect.bottom) * 0.5;
            self.render_target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: rect.left + 18.0,
                        y: cy,
                    },
                    radiusX: 4.0,
                    radiusY: 4.0,
                },
                &dot_br,
            );
            let w = rect.right - rect.left;
            self.draw_text(
                left,
                D2D_RECT_F {
                    left: rect.left + 26.0,
                    top: rect.top,
                    right: rect.left + w * 0.54 - 4.0,
                    bottom: rect.bottom,
                },
                &l_fmt,
                &fg_br,
            );
            self.draw_text(
                right,
                D2D_RECT_F {
                    left: rect.left + w * 0.54 + 4.0,
                    top: rect.top,
                    right: rect.right - 14.0,
                    bottom: rect.bottom,
                },
                &r_fmt,
                &sec_br,
            );
        }
    }
}

impl Drop for IslandRenderer {
    fn drop(&mut self) {
        unsafe {
            if !self.dib_bitmap.is_invalid() {
                let _ = DeleteObject(self.dib_bitmap);
            }
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

pub(crate) fn local_system_time_pub() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

fn local_system_time() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

pub(crate) fn short_weekday(dow: u16) -> &'static str {
    match dow {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        _ => "Sat",
    }
}

fn long_weekday(dow: u16) -> &'static str {
    match dow {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    }
}

pub(crate) fn short_month(m: u16) -> &'static str {
    match m {
        1 => "Jan", 2 => "Feb", 3 => "Mar", 4 => "Apr", 5 => "May", 6 => "Jun",
        7 => "Jul", 8 => "Aug", 9 => "Sep", 10 => "Oct", 11 => "Nov", _ => "Dec",
    }
}

fn long_month(m: u16) -> &'static str {
    match m {
        1 => "January", 2 => "February", 3 => "March", 4 => "April", 5 => "May", 6 => "June",
        7 => "July", 8 => "August", 9 => "September", 10 => "October", 11 => "November", _ => "December",
    }
}

pub(crate) fn format_clock(dt: &SYSTEMTIME, settings: &Settings) -> String {
    match settings.clock_format {
        ClockFormat::Hour24 => {
            if settings.show_seconds {
                format!("{:02}:{:02}:{:02}", dt.wHour, dt.wMinute, dt.wSecond)
            } else {
                format!("{:02}:{:02}", dt.wHour, dt.wMinute)
            }
        }
        ClockFormat::Hour12 | ClockFormat::System => {
            let is_pm = dt.wHour >= 12;
            let hour12 = match dt.wHour % 12 {
                0 => 12,
                h => h,
            };
            let suffix = if is_pm { "PM" } else { "AM" };
            if settings.show_seconds {
                format!("{}:{:02}:{:02} {}", hour12, dt.wMinute, dt.wSecond, suffix)
            } else {
                format!("{}:{:02} {}", hour12, dt.wMinute, suffix)
            }
        }
    }
}

pub(crate) unsafe fn draw_battery_ring_on_rt(
    rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    radius: f32,
    pct: u8,
    charging: bool,
    opacity: f32,
) {
    let col = if pct <= 20 && !charging {
        RgbaColor::new(0.94, 0.27, 0.27, 1.0)
    } else {
        RgbaColor::new(0.18, 0.84, 0.44, 1.0)
    };
    let bg_col = D2D1_COLOR_F { r: col.r, g: col.g, b: col.b, a: 0.24 * opacity };
    let fg_col = D2D1_COLOR_F { r: col.r, g: col.g, b: col.b, a: 0.96 * opacity };
    if let (Ok(bg_br), Ok(ring_br)) = (
        rt.CreateSolidColorBrush(&bg_col, None),
        rt.CreateSolidColorBrush(&fg_col, None),
    ) {
        rt.DrawEllipse(
            &D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: cy }, radiusX: radius, radiusY: radius },
            &bg_br,
            2.0,
            None,
        );
        let frac = (pct as f32 / 100.0).clamp(0.08, 1.0);
        let segs = ((frac * 18.0).round() as usize).max(2);
        let mut prev = D2D_POINT_2F {
            x: cx,
            y: cy - radius,
        };
        for i in 1..=segs {
            let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / segs as f32) * frac * std::f32::consts::TAU;
            let pt = D2D_POINT_2F {
                x: cx + ang.cos() * radius,
                y: cy + ang.sin() * radius,
            };
            rt.DrawLine(prev, pt, &ring_br, 2.1, None);
            prev = pt;
        }
        if charging {
            rt.DrawLine(
                D2D_POINT_2F { x: cx + 1.0, y: cy - 3.5 },
                D2D_POINT_2F { x: cx - 1.5, y: cy + 0.3 },
                &ring_br,
                1.3,
                None,
            );
            rt.DrawLine(
                D2D_POINT_2F { x: cx - 1.5, y: cy + 0.3 },
                D2D_POINT_2F { x: cx + 1.4, y: cy + 0.3 },
                &ring_br,
                1.3,
                None,
            );
            rt.DrawLine(
                D2D_POINT_2F { x: cx + 1.4, y: cy + 0.3 },
                D2D_POINT_2F { x: cx - 1.0, y: cy + 3.5 },
                &ring_br,
                1.3,
                None,
            );
        }
    }
}

fn format_mmss(total_sec: u32) -> String {
    format!("{}:{:02}", total_sec / 60, total_sec % 60)
}

fn format_rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else {
        format!("{:.0} KB/s", kbps)
    }
}

fn days_in_month_count(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}
