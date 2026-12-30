#![windows_subsystem = "windows"]

mod data_entry_ui;
mod identity_ui;
mod studio_ui;
mod workspace_ui;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use lumora_core::{
    AVATARS, AccentMode, AnimationStyle, AvatarGroup, BackdropMaterial, CONTROL_MUTEX_NAME,
    CalendarEventItem, ClockFormat, ContourBorderMode, EdgeLightMode, FinanceEntry,
    LumoraUserData, NoteItem, NotificationHistoryItem, OFFICIAL_WEBSITE_URL, PRODUCT_TAGLINE,
    PRODUCT_VERSION, PinnedWebSite, Position, ProgressStyle, QuickNote, RgbaColor,
    RuntimeTelemetry, STORE_PROTOCOL_URL, STUDIO_NAME, STUDIO_TAGLINE, Settings, ShapeStyle, ShelfItem,
    SpectrumStyle, THEME_PALETTES, calendar, credentials, ipc, live_data, prayer, reminders,
    storage, updater, wallpapers, widgets,
};
use windows::Foundation::Numerics::Matrix3x2;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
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
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWINDOWATTRIBUTE,
    DwmSetWindowAttribute,
};

#[repr(C)]
struct DwmMargins {
    cx_left_width: i32,
    cx_right_width: i32,
    cy_top_height: i32,
    cy_bottom_height: i32,
}

unsafe fn extend_dwm_glass_frame(hwnd: HWND) {
    let lib = windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::w!("dwmapi.dll"));
    if let Ok(hmod) = lib {
        if let Some(p) = windows::Win32::System::LibraryLoader::GetProcAddress(
            hmod,
            windows::core::s!("DwmExtendFrameIntoClientArea"),
        ) {
            let func: unsafe extern "system" fn(HWND, *const DwmMargins) -> i32 = std::mem::transmute(p);
            let margins = DwmMargins { cx_left_width: -1, cx_right_width: -1, cy_top_height: -1, cy_bottom_height: -1 };
            let _ = func(hwnd, &margins);
        }
    }
}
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
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetClientRect, GetMessageW, GetSystemMetrics, GWLP_USERDATA, HTCAPTION, HTCLIENT,
    ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_HAND, IsIconic, LoadCursorW, LR_DEFAULTCOLOR, MSG,
    PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    SWP_NOACTIVATE, SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TranslateMessage, WM_CHAR, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_SETICON, WM_SETCURSOR,
    WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_POPUP,
};

const ICON_PNG: &[u8] = include_bytes!("../../../../assets/brand/lumora-icon-128.png");

const WIN_W: f32 = 1020.0;
const WIN_H: f32 = 700.0;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn K32EmptyWorkingSet(h_process: isize) -> i32;
}

fn trim_control_working_set() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

const NOTCH_PAGE_SPECS: &[(&str, &str)] = &[
    ("home", "Home"),
    ("music", "Music"),
    ("focus", "Focus"),
    ("water", "Water"),
    ("shelf", "Shelf"),
    ("transfer", "Transfer"),
    ("tasks", "Tasks"),
    ("calendar", "Calendar"),
    ("weather", "Weather"),
    ("prayer", "Prayer"),
    ("finance", "Finance"),
    ("control", "Control"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceMode {
    Notch,
    Themes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavTab {
    Overview = 0,
    Workspace = 1,
    Widgets = 2,
    Notifications = 4,
    Tools = 5,
    Identity = 6,
    Geometry = 7,
    Themes = 8,
    Modules = 10,
    About = 11,
    Profiles = 12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditingField {
    None,
    Name,
    Task,
    Reminder,
    QuickNote,
    CalendarUrl,
    GithubUser,
    WeatherCity,
    SecretToken,
    FinBudget,
    FinAmount,
    FinCategory,
    CalTitle,
    CalTime,
    SiteName,
    SiteUrl,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Action {
    Minimize,
    Close,
    SetSurfaceMode(SurfaceMode),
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
    SetEdgeLight(EdgeLightMode),
    SetAnimStyle(AnimationStyle),
    SetFps(u32),
    SetProgressStyle(ProgressStyle),
    SetSpectrumStyle(SpectrumStyle),
    SetClockFormat(ClockFormat),
    SetHotkeyMod(&'static str),
    SelectTheme(usize),
    SelectAvatar(usize),
    SelectCustomAvatar,
    UploadCustomAvatar,
    SetAvatarFilter(u8),
    SetRingColor(&'static str),
    SelectProfile(usize),
    SelectWallpaper(usize),
    ShuffleWallpaper,
    SetWidgetCat(usize),
    ToggleNotchWidget(usize),
    SaveWindowLayoutNow,
    RestoreWindowLayout(usize),
    DeleteWindowLayout(u64),
    SelectPrayerCity(usize),
    RunStudioTool(u8),
    FocusGithubInput,
    FocusWeatherCityInput,
    SaveFeedHandles,
    FocusSecretTokenInput,
    SelectSecretService(usize),
    SaveSelectedToken,
    FocusNameInput,
    FocusTaskInput,
    AddTask,
    ToggleTask(u64),
    DeleteTask(u64),
    FocusReminderInput,
    AddReminder,
    ToggleReminder(u64),
    DeleteReminder(u64),
    FocusQuickNoteInput,
    AddQuickNote,
    DeleteQuickNote(u64),
    FocusCalendarUrlInput,
    SyncCalendarIcs,
    ToggleClearPinned,
    ClearControlClipboard,
    PinControlClip(u64),
    CopyControlClip(u64),
    AddControlShelfFile,
    OpenShelfFolder,
    OpenControlShelfItem(usize),
    RemoveControlShelfItem(usize),
    SendTestNotification,
    DismissControlNotif(u64),
    ClearControlNotifs,
    ToggleQuickTool(usize),
    LaunchQuickTool(u8),
    TogglePinnedTrayApp(usize),
    MoveModule(usize, i32),
    ToggleModuleEnabled(usize),
    ClearSavedItems,
    CheckForUpdates,
    InstallFoundUpdate,
    OpenDataFolder,
    OpenWebsite,
    OpenStoreUpdates,
    ToggleNotchPage(usize),
    ExtractWallpaperAccent,
    SetWaterGoal(u32),
    AddControlWaterMl(u32),
    ResetControlWater,
    SetPomodoroWorkMins(u32),
    SetPomodoroBreakMins(u32),
    ControlFocusCmd(u8),
    SetFinanceCurrency(&'static str),
    FocusFinBudgetInput,
    SaveFinanceBudget,
    ToggleControlFinanceMode,
    FocusFinAmountInput,
    FocusFinCatInput,
    AddControlFinanceEntry,
    DeleteControlFinanceEntry(u64),
    ClearControlFinance,
    FocusCalTitleInput,
    FocusCalTimeInput,
    AddControlCalEvent,
    DeleteControlCalEvent(usize),
    ClearControlCalEvents,
    ClearControlShelf,
    ClearWeatherCity,
    ClearPrayerCity,
    FocusSiteNameInput,
    FocusSiteUrlInput,
    AddControlSite,
    OpenControlSite(usize),
    RemoveControlSite(usize),
    Slider(&'static str, f32, f32),
}

pub(crate) struct HitBox {
    pub(crate) rect: D2D_RECT_F,
    pub(crate) action: Action,
}

pub(crate) struct ControlState {
    pub(crate) surface_mode: SurfaceMode,
    pub(crate) tab: NavTab,
    pub(crate) scroll_y: f32,
    pub(crate) max_scroll: f32,
    pub(crate) settings: Settings,
    pub(crate) user_data: LumoraUserData,
    pub(crate) runtime: RuntimeTelemetry,
    pub(crate) overlay_online: bool,
    pub(crate) portable: bool,
    pub(crate) store_packaged: bool,
    pub(crate) avatar_filter: u8,
    pub(crate) widget_cat_filter: usize,
    pub(crate) selected_secret_svc: usize,
    pub(crate) editing: EditingField,
    pub(crate) task_draft: String,
    pub(crate) rem_draft: String,
    pub(crate) note_draft: String,
    pub(crate) ics_draft: String,
    pub(crate) ics_status: String,
    pub(crate) github_draft: String,
    pub(crate) weather_draft: String,
    pub(crate) token_draft: String,
    pub(crate) fin_budget_draft: String,
    pub(crate) fin_is_income: bool,
    pub(crate) fin_amount_draft: String,
    pub(crate) fin_cat_draft: String,
    pub(crate) cal_title_draft: String,
    pub(crate) cal_time_draft: String,
    pub(crate) site_name_draft: String,
    pub(crate) site_url_draft: String,
    pub(crate) clear_include_pinned: bool,
    pub(crate) update_status: String,
    pub(crate) pending_update: Option<updater::ReleaseUpdateInfo>,
    pub(crate) saved_counts: (usize, usize, usize),
    pub(crate) last_data_mtime: Option<SystemTime>,
    pub(crate) hovered_idx: Option<usize>,
    pub(crate) dragging_slider: Option<(D2D_RECT_F, &'static str, f32, f32)>,
    pub(crate) hits: Vec<HitBox>,
}

pub(crate) struct ControlUi {
    pub(crate) d2d: ID2D1Factory,
    pub(crate) dwrite: IDWriteFactory,
    pub(crate) rt: ID2D1RenderTarget,
    pub(crate) dc_rt: ID2D1DCRenderTarget,
    pub(crate) mem_dc: HDC,
    pub(crate) dib: HBITMAP,
    pub(crate) dib_w: i32,
    pub(crate) dib_h: i32,
    pub(crate) _round_stroke: Option<ID2D1StrokeStyle>,
    pub(crate) icon_bmp: Option<ID2D1Bitmap>,
    pub(crate) active_avatar_bmp: Option<(String, ID2D1Bitmap)>,
    pub(crate) avatar_bmps: Vec<(String, ID2D1Bitmap)>,
    pub(crate) wall_bmps: Vec<(&'static str, ID2D1Bitmap)>,
    pub(crate) custom_avatar_bmp: Option<ID2D1Bitmap>,
    pub(crate) did_first_trim: bool,
    pub(crate) dpi_scale: f32,
}

pub(crate) fn c(hex: u32, a: f32) -> D2D1_COLOR_F {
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

fn copy_text_to_clipboard(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let w = wide(text);
        let bytes_len = w.len() * std::mem::size_of::<u16>();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes_len) {
            let ptr = GlobalLock(hmem);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr() as *const u8, ptr as *mut u8, bytes_len);
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(13, windows::Win32::Foundation::HANDLE(hmem.0));
            }
        }
        let _ = CloseClipboard();
    }
}

fn run_quick_tool_ctrl(cmd: u8) {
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
        _ => {}
    }
}

fn decode_thumb_scaled(rt: &ID2D1RenderTarget, bytes: &[u8], max_w: u32, max_h: u32) -> Option<ID2D1Bitmap> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(
                &frame,
                max_w,
                max_h,
                windows::Win32::Graphics::Imaging::WICBitmapInterpolationModeLinear,
            )
            .ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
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
        converter.CopyPixels(std::ptr::null(), stride, &mut pixels).ok()?;
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(pixels.as_ptr().cast()), stride, &props).ok()
    }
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
            let dc_rt = d2d.CreateDCRenderTarget(&rt_props)?;
            let rt: ID2D1RenderTarget = dc_rt.cast()?;
            let mem_dc = CreateCompatibleDC(HDC::default());
            let icon_bmp = decode_png(&rt, ICON_PNG);
            // Decode 26 Companion Avatars & 4K Wallpaper thumbnails lazily on demand
            let avatar_bmps = Vec::new();
            let wall_bmps = Vec::new();
            let custom_avatar_bmp = storage::load_custom_avatar_png()
                .and_then(|bytes| decode_thumb_scaled(&rt, &bytes, 48, 48));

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
                active_avatar_bmp: None,
                avatar_bmps,
                wall_bmps,
                custom_avatar_bmp,
                did_first_trim: false,
                dpi_scale,
            })
        }
    }

    fn ensure_active_avatar(&mut self, avatar_id: &str) {
        if let Some((ref cur_id, _)) = self.active_avatar_bmp {
            if cur_id.eq_ignore_ascii_case(avatar_id) {
                return;
            }
        }
        if let Some(av) = AVATARS.iter().find(|a| a.id.eq_ignore_ascii_case(avatar_id)).or_else(|| AVATARS.first()) {
            if let Some(bmp) = decode_thumb_scaled(&self.rt, av.png_bytes, 48, 48) {
                self.active_avatar_bmp = Some((av.id.to_string(), bmp));
            }
        }
    }

    fn ensure_all_avatars(&mut self) {
        if !self.avatar_bmps.is_empty() {
            return;
        }
        let mut out = Vec::with_capacity(AVATARS.len());
        for av in AVATARS {
            if let Some(bmp) = decode_thumb_scaled(&self.rt, av.png_bytes, 64, 64) {
                out.push((av.id.to_string(), bmp));
            }
        }
        self.avatar_bmps = out;
    }

    fn ensure_wall_thumbs(&mut self) {
        if !self.wall_bmps.is_empty() {
            return;
        }
        let mut out = Vec::with_capacity(wallpapers::WALLPAPERS.len());
        for wp in wallpapers::WALLPAPERS {
            if let Some(bmp) = decode_thumb_scaled(&self.rt, wp.bytes, 180, 108) {
                out.push((wp.id, bmp));
            }
        }
        self.wall_bmps = out;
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

    pub(crate) fn draw_text(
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

    pub(crate) unsafe fn draw_card(&self, rect: D2D_RECT_F, title: &str) {
        let shadow_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rect.left - 1.5,
                top: rect.top - 0.5,
                right: rect.right + 1.5,
                bottom: rect.bottom + 2.5,
            },
            radiusX: 19.5,
            radiusY: 19.5,
        };
        if let Ok(sh) = self.rt.CreateSolidColorBrush(&c(0x000000, 0.24), None) {
            self.rt.FillRoundedRectangle(&shadow_rr, &sh);
        }

        let rr = D2D1_ROUNDED_RECT { rect, radiusX: 18.0, radiusY: 18.0 };
        if let Ok(bg) = self.rt.CreateSolidColorBrush(&c(0x1C1C21, 0.72), None) {
            self.rt.FillRoundedRectangle(&rr, &bg);
        }

        // Subtle inner Liquid Glass surface sheen
        let sheen_stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: c(0xFFFFFF, 0.06) },
            D2D1_GRADIENT_STOP { position: 0.5, color: c(0xFFFFFF, 0.012) },
            D2D1_GRADIENT_STOP { position: 1.0, color: c(0xFFFFFF, 0.025) },
        ];
        if let Ok(sc) = self.rt.CreateGradientStopCollection(&sheen_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: rect.left, y: rect.top },
                endPoint: D2D_POINT_2F { x: rect.left, y: rect.bottom },
            };
            if let Ok(lbr) = self.rt.CreateLinearGradientBrush(&lp, None, &sc) {
                self.rt.FillRoundedRectangle(&rr, &lbr);
            }
        }

        // Diagonal specular Liquid Glass catchlight stroke
        let rim_stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: c(0xFFFFFF, 0.28) },
            D2D1_GRADIENT_STOP { position: 0.45, color: c(0xFFFFFF, 0.05) },
            D2D1_GRADIENT_STOP { position: 1.0, color: c(0xFFFFFF, 0.14) },
        ];
        if let Ok(sc) = self.rt.CreateGradientStopCollection(&rim_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: rect.left, y: rect.top },
                endPoint: D2D_POINT_2F { x: rect.right, y: rect.bottom },
            };
            if let Ok(rbr) = self.rt.CreateLinearGradientBrush(&lp, None, &sc) {
                self.rt.DrawRoundedRectangle(&rr, &rbr, 1.0, None);
            }
        }

        if !title.is_empty() {
            self.draw_text(
                "Segoe UI Variable Display",
                title,
                D2D_RECT_F {
                    left: rect.left + 20.0,
                    top: rect.top + 12.0,
                    right: rect.right - 20.0,
                    bottom: rect.top + 35.0,
                },
                14.0,
                2,
                0,
                c(0xF5F5F7, 0.98),
            );
        }
    }

    pub(crate) unsafe fn draw_btn(&self, rect: D2D_RECT_F, label: &str, primary: bool, hovered: bool) {
        let rad = (rect.bottom - rect.top) * 0.48;
        let rr = D2D1_ROUNDED_RECT { rect, radiusX: rad, radiusY: rad };
        let (bg_col, bd_col, txt_col) = if primary {
            (
                c(if hovered { 0x2897FF } else { 0x0A84FF }, 0.90),
                c(0xFFFFFF, if hovered { 0.36 } else { 0.24 }),
                c(0xFFFFFF, 1.0),
            )
        } else {
            (
                c(0xFFFFFF, if hovered { 0.14 } else { 0.08 }),
                c(0xFFFFFF, if hovered { 0.24 } else { 0.13 }),
                c(0xF5F5F7, 0.96),
            )
        };
        if let (Ok(b_br), Ok(bd_br)) = (
            self.rt.CreateSolidColorBrush(&bg_col, None),
            self.rt.CreateSolidColorBrush(&bd_col, None),
        ) {
            self.rt.FillRoundedRectangle(&rr, &b_br);
            self.rt.DrawRoundedRectangle(&rr, &bd_br, 0.9, None);
        }
        self.draw_text("Segoe UI Variable Text", label, rect, 11.8, 1, 1, txt_col);
    }

    pub(crate) unsafe fn draw_toggle(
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
            c(0xF5F5F7, 0.98),
        );
        self.draw_text(
            "Segoe UI Variable Text",
            hint,
            D2D_RECT_F { left: x, top: y + 22.0, right: x + w - 60.0, bottom: y + 40.0 },
            11.0,
            0,
            0,
            c(0x98989D, 0.92),
        );

        let sw_rc = D2D_RECT_F { left: x + w - 44.0, top: y + 10.0, right: x + w, bottom: y + 34.0 };
        hits.push(HitBox { rect: row_rc, action: Action::ToggleBool(key) });

        if let (Ok(bg), Ok(bd), Ok(knob)) = (
            self.rt.CreateSolidColorBrush(&if on { c(0x30D158, 0.94) } else { c(0xFFFFFF, 0.13) }, None),
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, if on { 0.28 } else { 0.15 }), None),
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, if on { 0.99 } else { 0.86 }), None),
        ) {
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: sw_rc, radiusX: 12.0, radiusY: 12.0 }, &bg);
            self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: sw_rc, radiusX: 12.0, radiusY: 12.0 }, &bd, 0.8, None);
            let kx = if on { sw_rc.right - 12.0 } else { sw_rc.left + 12.0 };
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: (sw_rc.top + sw_rc.bottom) * 0.5 },
                    radiusX: 9.0,
                    radiusY: 9.0,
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
            c(0xF5F5F7, 0.98),
        );
        self.draw_text(
            "Consolas",
            val_label,
            D2D_RECT_F { left: x + w - 86.0, top: y, right: x + w, bottom: y + 20.0 },
            11.4,
            1,
            2,
            c(0xAEAEB2, 0.96),
        );

        let track = D2D_RECT_F { left: x, top: y + 27.0, right: x + w, bottom: y + 31.0 };
        let hit_rc = D2D_RECT_F { left: x - 4.0, top: y + 18.0, right: x + w + 4.0, bottom: y + 40.0 };
        hits.push(HitBox { rect: hit_rc, action: Action::Slider(key, min, max) });

        let ratio = ((val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        if let (Ok(t_br), Ok(f_br), Ok(halo), Ok(k_br)) = (
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.14), None),
            self.rt.CreateSolidColorBrush(&c(0xF5F5F7, 0.90), None),
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.20), None),
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.99), None),
        ) {
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: track, radiusX: 2.0, radiusY: 2.0 }, &t_br);
            let fw = (w * ratio).max(4.0);
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: D2D_RECT_F { right: x + fw, ..track }, radiusX: 2.0, radiusY: 2.0 },
                &f_br,
            );
            let kx = x + w * ratio;
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: y + 29.0 },
                    radiusX: 9.2,
                    radiusY: 9.2,
                },
                &halo,
            );
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: y + 29.0 },
                    radiusX: 6.4,
                    radiusY: 6.4,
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
            c(0xF5F5F7, 0.98),
        );
        let gap = 8.0;
        let cw = (w - gap * (items.len().saturating_sub(1) as f32)) / items.len().max(1) as f32;
        for (i, (lbl, active, act)) in items.iter().enumerate() {
            let cx0 = x + (i as f32) * (cw + gap);
            let rc = D2D_RECT_F { left: cx0, top: y + 24.0, right: cx0 + cw, bottom: y + 54.0 };
            hits.push(HitBox { rect: rc, action: *act });
            let (bg_col, bd_col, txt_col) = if *active {
                (c(0xF5F5F7, 0.96), c(0xFFFFFF, 0.55), c(0x111114, 1.0))
            } else {
                (c(0xFFFFFF, 0.075), c(0xFFFFFF, 0.13), c(0xE5E5EA, 0.88))
            };
            if let (Ok(bg), Ok(bd)) = (
                self.rt.CreateSolidColorBrush(&bg_col, None),
                self.rt.CreateSolidColorBrush(&bd_col, None),
            ) {
                let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 15.0, radiusY: 15.0 };
                self.rt.FillRoundedRectangle(&rr, &bg);
                self.rt.DrawRoundedRectangle(&rr, &bd, 0.85, None);
            }
            self.draw_text(
                "Segoe UI Variable Text",
                lbl,
                rc,
                11.5,
                if *active { 2 } else { 1 },
                1,
                txt_col,
            );
        }
    }

    unsafe fn draw_preview_stage(&self, x: f32, y: f32, w: f32, settings: &Settings) {
        let stage = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + 124.0 };
        let rr = D2D1_ROUNDED_RECT { rect: stage, radiusX: 18.0, radiusY: 18.0 };
        if let (Ok(bg), Ok(bd)) = (
            self.rt.CreateSolidColorBrush(&c(0x151519, 0.74), None),
            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.14), None),
        ) {
            self.rt.FillRoundedRectangle(&rr, &bg);
            self.rt.DrawRoundedRectangle(&rr, &bd, 0.95, None);
        }

        let colors = settings.resolved_colors();
        let is_line = settings.shape_style == ShapeStyle::Line && !settings.position.is_bottom();
        let pw = if is_line { 180.0 } else { 248.0 };
        let ph = if is_line { 10.0 } else { 38.0 };
        let px = x + (w - pw) * 0.5;
        let is_notch = matches!(settings.shape_style, ShapeStyle::Notch | ShapeStyle::Line)
            && !settings.position.is_bottom();
        let py = if is_notch { y + 2.0 } else { y + 14.0 };
        let radius = match settings.shape_style {
            ShapeStyle::Notch => 16.0,
            ShapeStyle::Pill => 19.0,
            ShapeStyle::Win11 => 11.0,
            ShapeStyle::Line => 5.0,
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
        if !is_line {
            let av_bmp = if settings.avatar_id.eq_ignore_ascii_case("custom") {
                self.custom_avatar_bmp
                    .as_ref()
                    .or_else(|| self.active_avatar_bmp.as_ref().map(|(_, b)| b))
            } else {
                self.active_avatar_bmp
                    .as_ref()
                    .map(|(_, b)| b)
                    .or_else(|| {
                        self.avatar_bmps
                            .iter()
                            .find(|(id, _)| id.eq_ignore_ascii_case(&settings.avatar_id))
                            .map(|(_, b)| b)
                    })
            };
            if let Some(bmp) = av_bmp {
                self.rt.DrawBitmap(
                    bmp,
                    Some(&D2D_RECT_F { left: px + 10.0, top: py + 7.0, right: px + 34.0, bottom: py + 31.0 }),
                    alpha,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            self.draw_text(
                "Segoe UI Variable Display",
                &settings.display_name,
                D2D_RECT_F { left: px + 40.0, top: py, right: px + 145.0, bottom: py + ph },
                12.2,
                2,
                0,
                rgba_to_d2d(colors.fg, alpha),
            );
            self.draw_text(
                "Segoe UI Variable Text",
                "09:41 AM",
                D2D_RECT_F { left: px + 140.0, top: py, right: px + pw - 14.0, bottom: py + ph },
                11.5,
                1,
                2,
                rgba_to_d2d(colors.secondary, alpha),
            );
        }

        let shape_name = match settings.shape_style {
            ShapeStyle::Notch => "NOTCH",
            ShapeStyle::Pill => "PILL",
            ShapeStyle::Win11 => "WIN11",
            ShapeStyle::Line => "SLIM LINE",
        };
        let cap = format!("Live Silhouette Preview  |  {}  |  {}", shape_name, settings.theme_preset);
        self.draw_text(
            "Segoe UI Variable Text",
            &cap,
            D2D_RECT_F { left: x, top: y + 92.0, right: x + w, bottom: y + 116.0 },
            11.5,
            0,
            1,
            c(0x98989D, 1.0),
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
        self.ensure_active_avatar(&st.settings.avatar_id);
        if st.surface_mode == SurfaceMode::Themes || st.tab == NavTab::Themes {
            self.ensure_wall_thumbs();
        }
        if st.tab == NavTab::Identity {
            self.ensure_all_avatars();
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

            // Smoked Apple Carbon Obsidian translucent glass base (DWM Acrylic composites behind)
            self.rt.Clear(Some(&c(0x111114, 0.80)));
            self.fill_glow(220.0, 26.0, 420.0, 230.0, c(0xC99F68, 0.08));
            self.fill_glow(WIN_W * 0.52, 34.0, 440.0, 220.0, c(0x8899AA, 0.07));
            self.fill_glow(WIN_W - 110.0, 50.0, 380.0, 230.0, c(0x6E8299, 0.07));

            // Floating Frosted Top Header: Brand + 2-Segment Apple Pill Switcher + Status & Traffic Controls
            if let (Ok(hbg), Ok(hbd)) = (
                self.rt.CreateSolidColorBrush(&c(0x18181C, 0.58), None),
                self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.08), None),
            ) {
                self.rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: WIN_W, bottom: 70.0 }, &hbg);
                self.rt.DrawLine(D2D_POINT_2F { x: 0.0, y: 70.0 }, D2D_POINT_2F { x: WIN_W, y: 70.0 }, &hbd, 1.0, None);
            }

            if let Some(ref icon) = self.icon_bmp {
                self.rt.DrawBitmap(
                    icon,
                    Some(&D2D_RECT_F { left: 22.0, top: 18.0, right: 54.0, bottom: 50.0 }),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            self.draw_text("Segoe UI Variable Display", "Lumora", D2D_RECT_F { left: 62.0, top: 14.0, right: 205.0, bottom: 37.0 }, 16.5, 2, 0, c(0xF5F5F7, 0.98));
            let live_dot = if st.overlay_online && st.settings.enabled { c(0x30D158, 1.0) } else { c(0x8E8E93, 1.0) };
            if let Ok(dbr) = self.rt.CreateSolidColorBrush(&live_dot, None) {
                self.rt.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: 66.0, y: 46.0 }, radiusX: 3.2, radiusY: 3.2 }, &dbr);
            }
            let live_sub = if st.overlay_online && st.settings.enabled {
                format!("Live  ·  v{}", PRODUCT_VERSION)
            } else {
                format!("Paused  ·  v{}", PRODUCT_VERSION)
            };
            self.draw_text("Segoe UI Variable Text", &live_sub, D2D_RECT_F { left: 75.0, top: 37.0, right: 220.0, bottom: 56.0 }, 10.6, 1, 0, c(0x98989D, 0.95));

            // Center 2-Segment Apple Frosted Glass Pill Switcher: [ Notch Studio | Appearance & Glass ]
            let sw_track = D2D_RECT_F { left: 288.0, top: 15.0, right: 696.0, bottom: 55.0 };
            if let (Ok(tbg), Ok(tbd)) = (
                self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.075), None),
                self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.15), None),
            ) {
                let trr = D2D1_ROUNDED_RECT { rect: sw_track, radiusX: 20.0, radiusY: 20.0 };
                self.rt.FillRoundedRectangle(&trr, &tbg);
                self.rt.DrawRoundedRectangle(&trr, &tbd, 0.85, None);
            }
            let seg_w = (sw_track.right - sw_track.left - 12.0) / 2.0;
            let seg_specs = [
                (SurfaceMode::Notch, "Notch Studio"),
                (SurfaceMode::Themes, "Appearance & Glass"),
            ];
            for (idx, (mode, label)) in seg_specs.iter().enumerate() {
                let x0 = sw_track.left + 4.0 + (idx as f32) * (seg_w + 4.0);
                let seg_rc = D2D_RECT_F { left: x0, top: sw_track.top + 4.0, right: x0 + seg_w, bottom: sw_track.bottom - 4.0 };
                let active = st.surface_mode == *mode;
                let hov = st.hovered_idx == Some(st.hits.len());
                st.hits.push(HitBox { rect: seg_rc, action: Action::SetSurfaceMode(*mode) });
                if active {
                    if let Ok(pbr) = self.rt.CreateSolidColorBrush(&c(0xF5F5F7, 0.96), None) {
                        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: seg_rc, radiusX: 16.0, radiusY: 16.0 }, &pbr);
                    }
                } else if hov {
                    if let Ok(hbr) = self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.085), None) {
                        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: seg_rc, radiusX: 16.0, radiusY: 16.0 }, &hbr);
                    }
                }
                self.draw_text(
                    "Segoe UI Variable Text",
                    label,
                    seg_rc,
                    12.2,
                    2,
                    1,
                    if active { c(0x111114, 1.0) } else { c(0xE5E5EA, 0.88) },
                );
            }

            // Top-Right Quick Polarity + Show/Hide + Soft Circular Window Controls
            let pol_rc = D2D_RECT_F { left: WIN_W - 292.0, top: 19.0, right: WIN_W - 208.0, bottom: 51.0 };
            let h_pol = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: pol_rc, action: Action::ToggleBool("notch_light_mode") });
            self.draw_btn(pol_rc, if st.settings.notch_light_mode { "Light Glass" } else { "Dark Glass" }, st.settings.notch_light_mode, h_pol);

            let tog_rc = D2D_RECT_F { left: WIN_W - 200.0, top: 19.0, right: WIN_W - 96.0, bottom: 51.0 };
            let min_rc = D2D_RECT_F { left: WIN_W - 84.0, top: 20.0, right: WIN_W - 54.0, bottom: 50.0 };
            let cls_rc = D2D_RECT_F { left: WIN_W - 46.0, top: 20.0, right: WIN_W - 16.0, bottom: 50.0 };

            let h_tog = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: tog_rc, action: Action::ToggleNotchVisibility });
            self.draw_btn(tog_rc, "Show / Hide", false, h_tog);

            let h_min = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: min_rc, action: Action::Minimize });
            self.draw_btn(min_rc, "-", false, h_min);

            let h_cls = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: cls_rc, action: Action::Close });
            if let Ok(cbr) = self.rt.CreateSolidColorBrush(&if h_cls { c(0xFF453A, 0.85) } else { c(0xFFFFFF, 0.08) }, None) {
                self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: cls_rc, radiusX: 15.0, radiusY: 15.0 }, &cbr);
            }
            self.draw_text("Segoe UI Variable Text", "x", cls_rc, 12.0, 2, 1, c(0xF5F5F7, 0.95));

            // Breathable Sub-Navigation Horizontal Pill Strip (y = 77..107)
            let notch_tabs: &[(NavTab, &str)] = &[
                (NavTab::Overview, "Home & Pages"),
                (NavTab::Identity, "Identity & 26 Faces"),
                (NavTab::Workspace, "Focus, Finance & World"),
                (NavTab::Geometry, "Shape & Motion"),
                (NavTab::Notifications, "Alerts, Tray & Tools"),
                (NavTab::Modules, "Engine & Hotkeys"),
            ];
            let theme_tabs: &[(NavTab, &str)] = &[
                (NavTab::Themes, "21 Glass Themes & Wallpapers"),
                (NavTab::Widgets, "Widget Library (116)"),
                (NavTab::Profiles, "Profiles & Layouts"),
                (NavTab::About, "About Lumora v1.0.0"),
            ];
            let sub_tabs = match st.surface_mode {
                SurfaceMode::Notch => notch_tabs,
                SurfaceMode::Themes => theme_tabs,
            };
            let cx = 32.0;
            let cw = WIN_W - 64.0;
            let gap = 8.0;
            let pill_w = (cw - gap * (sub_tabs.len().saturating_sub(1) as f32)) / sub_tabs.len().max(1) as f32;
            for (idx, (t, lbl)) in sub_tabs.iter().enumerate() {
                let px0 = cx + (idx as f32) * (pill_w + gap);
                let prc = D2D_RECT_F { left: px0, top: 77.0, right: px0 + pill_w, bottom: 107.0 };
                let active = st.tab == *t;
                let hov = st.hovered_idx == Some(st.hits.len());
                st.hits.push(HitBox { rect: prc, action: Action::SelectTab(*t) });
                if let (Ok(bg), Ok(bd)) = (
                    self.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.14 } else if hov { 0.08 } else { 0.03 }), None),
                    self.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.28 } else { 0.07 }), None),
                ) {
                    let rr = D2D1_ROUNDED_RECT { rect: prc, radiusX: 15.0, radiusY: 15.0 };
                    self.rt.FillRoundedRectangle(&rr, &bg);
                    self.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.0 } else { 0.75 }, None);
                }
                self.draw_text(
                    "Segoe UI Variable Text",
                    lbl,
                    prc,
                    11.5,
                    if active { 2 } else { 1 },
                    1,
                    c(if active { 0xF5F5F7 } else { 0x98989D }, 1.0),
                );
            }

            if let Ok(line_br) = self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.06), None) {
                self.rt.DrawLine(D2D_POINT_2F { x: 0.0, y: 114.0 }, D2D_POINT_2F { x: WIN_W, y: 114.0 }, &line_br, 1.0, None);
            }

            // Scrollable body
            let body_clip = D2D_RECT_F { left: 0.0, top: 115.0, right: WIN_W, bottom: WIN_H };
            self.rt.PushAxisAlignedClip(&body_clip, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

            let mut y = 128.0 - st.scroll_y;
            let s = &st.settings.clone();

            match st.tab {
                NavTab::Overview => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    let qc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 148.0 };
                    self.draw_card(qc, "Notch Style, Polarity & Media Deck");
                    let hw = (cw - 54.0) * 0.5;
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, hw, "Light Glass Polarity", "Porcelain Frosted Light Glass vs Smoked Obsidian", s.notch_light_mode, "notch_light_mode");
                    self.draw_toggle(&mut st.hits, cx + 36.0 + hw, y + 40.0, hw, "Home Work Mode", "Show Focus, Tasks & Shelf quick cards on Home page", s.home_work_mode, "home_work_mode");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 88.0, hw, "Open Last Active Page", "Resume whichever notch page you opened most recently", s.notch_open_last_page, "notch_open_last_page");
                    self.draw_toggle(&mut st.hits, cx + 36.0 + hw, y + 88.0, hw, "Retro Cassette Deck", "Spinning dual-reel cassette HUD with synced lyrics", s.retro_cassette_mode, "retro_cassette_mode");
                    y += 164.0;

                    let pc_h = 152.0;
                    let pc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + pc_h };
                    self.draw_card(pc, "Enabled Notch Pages");
                    let cols = 6usize;
                    let pg_gap = 8.0;
                    let tw = (cw - 36.0 - pg_gap * (cols as f32 - 1.0)) / cols as f32;
                    for (i, &(_pid, plbl)) in NOTCH_PAGE_SPECS.iter().enumerate() {
                        let r = i / cols;
                        let col = i % cols;
                        let px0 = cx + 18.0 + (col as f32) * (tw + pg_gap);
                        let py0 = y + 44.0 + (r as f32) * 46.0;
                        let rc = D2D_RECT_F { left: px0, top: py0, right: px0 + tw, bottom: py0 + 38.0 };
                        let enabled = s.notch_pages_enabled.is_empty()
                            || s.notch_pages_enabled.iter().any(|x| x == NOTCH_PAGE_SPECS[i].0);
                        let hov = st.hovered_idx == Some(st.hits.len());
                        st.hits.push(HitBox { rect: rc, action: Action::ToggleNotchPage(i) });
                        if let (Ok(bg), Ok(bd)) = (
                            self.rt.CreateSolidColorBrush(&c(0xFFFFFF, if enabled { 0.14 } else if hov { 0.08 } else { 0.04 }), None),
                            self.rt.CreateSolidColorBrush(&c(if enabled { 0x30D158 } else { 0xFFFFFF }, if enabled { 0.55 } else { 0.11 }), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 13.0, radiusY: 13.0 };
                            self.rt.FillRoundedRectangle(&rr, &bg);
                            self.rt.DrawRoundedRectangle(&rr, &bd, if enabled { 1.1 } else { 0.8 }, None);
                        }
                        if let Ok(dot) = self.rt.CreateSolidColorBrush(&if enabled { c(0x30D158, 0.96) } else { c(0xFFFFFF, 0.18) }, None) {
                            self.rt.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: rc.left + 16.0, y: (rc.top + rc.bottom) * 0.5 }, radiusX: 4.0, radiusY: 4.0 }, &dot);
                        }
                        self.draw_text(
                            "Segoe UI Variable Text",
                            plbl,
                            D2D_RECT_F { left: rc.left + 26.0, right: rc.right - 8.0, ..rc },
                            11.5,
                            if enabled { 2 } else { 1 },
                            0,
                            c(if enabled { 0xF5F5F7 } else { 0x98989D }, 1.0),
                        );
                    }
                    y += pc_h + 16.0;

                    let card_l = D2D_RECT_F { left: cx, top: y, right: cx + cw * 0.49, bottom: y + 240.0 };
                    let card_r = D2D_RECT_F { left: cx + cw * 0.51, top: y, right: cx + cw, bottom: y + 240.0 };
                    self.draw_card(card_l, "Island Engine");
                    let lw = card_l.right - card_l.left - 36.0;
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 42.0, lw, "Enable Lumora Island", "Display floating notch on screen", s.enabled, "enabled");
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 88.0, lw, "Launch at Sign-In", "Start automatically with Windows", s.launch_at_startup, "launch_at_startup");
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 134.0, lw, "Auto-Hide Fullscreen", "Hide during fullscreen games & video", s.auto_hide_fullscreen, "auto_hide_fullscreen");
                    self.draw_toggle(&mut st.hits, card_l.left + 18.0, y + 180.0, lw, "Auto-Slim Maximized", "Flatten into slim bar when active window maximizes", s.auto_slim_maximized, "auto_slim_maximized");

                    self.draw_card(card_r, "Runtime & Actions");
                    let mode_label = if st.store_packaged {
                        "Mode: Microsoft Store Package"
                    } else if st.portable {
                        "Mode: Standalone Portable"
                    } else {
                        "Mode: Installed Desktop"
                    };
                    self.draw_text("Segoe UI Variable Text", mode_label, D2D_RECT_F { left: card_r.left + 18.0, top: y + 44.0, right: card_r.right - 18.0, bottom: y + 68.0 }, 12.5, 1, 0, c(0xAEAEB2, 1.0));
                    let r_btn = D2D_RECT_F { left: card_r.left + 18.0, top: y + 88.0, right: card_r.right - 18.0, bottom: y + 126.0 };
                    let h1 = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: r_btn, action: Action::RestartOverlay });
                    self.draw_btn(r_btn, "Restart Notch Engine", true, h1);

                    let d_btn = D2D_RECT_F { left: card_r.left + 18.0, top: y + 140.0, right: card_r.right - 18.0, bottom: y + 178.0 };
                    let h2 = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: d_btn, action: Action::ResetDefaults });
                    self.draw_btn(d_btn, "Reset Factory Defaults", false, h2);
                    y += 256.0;

                    let live_card = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 104.0 };
                    self.draw_card(live_card, "Live Hardware, Mic / Camera Dots & System Shortcuts");
                    let mic_lbl = if st.runtime.mic_active { "Mic: ACTIVE (Red Dot)" } else { "Mic: Idle" };
                    let cam_lbl = if st.runtime.cam_active { "Camera: ACTIVE (Green Dot)" } else { "Camera: Idle" };
                    let spd = if st.runtime.down_bps >= 1_048_576 {
                        format!("{:.1} MB/s", st.runtime.down_bps as f64 / 1_048_576.0)
                    } else {
                        format!("{:.0} KB/s", st.runtime.down_bps as f64 / 1024.0)
                    };
                    let wifi_lbl = if st.runtime.wifi_ssid.is_empty() {
                        format!("Down: {spd}")
                    } else {
                        format!("Wi-Fi: {}  |  Down: {spd}", st.runtime.wifi_ssid)
                    };
                    self.draw_text("Segoe UI Variable Text", &format!("{mic_lbl}    ·    {cam_lbl}"), D2D_RECT_F { left: cx + 18.0, top: y + 40.0, right: cx + cw - 200.0, bottom: y + 62.0 }, 12.0, 1, 0, c(0xE5E5EA, 1.0));
                    self.draw_text("Segoe UI Variable Text", &wifi_lbl, D2D_RECT_F { left: cx + 18.0, top: y + 66.0, right: cx + cw - 200.0, bottom: y + 90.0 }, 12.0, 0, 0, c(0x98989D, 1.0));

                    let tm_btn = D2D_RECT_F { left: cx + cw - 190.0, top: y + 48.0, right: cx + cw - 18.0, bottom: y + 84.0 };
                    let h_tm = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: tm_btn, action: Action::LaunchQuickTool(0) });
                    self.draw_btn(tm_btn, "Open Task Manager", true, h_tm);
                    y += 120.0;
                }
                NavTab::Workspace => {
                    y = crate::data_entry_ui::draw_focus_water_finance_world(self, st, cx, y, cw);
                    y = crate::workspace_ui::draw_workspace_tab(self, st, cx, y, cw);
                }
                NavTab::Widgets => {
                    y = crate::studio_ui::draw_widgets_tab(self, st, cx, y, cw);
                }
                NavTab::Notifications | NavTab::Tools => {
                    y = crate::workspace_ui::draw_notifications_tab(self, st, cx, y, cw);
                    y = crate::workspace_ui::draw_tools_tab(self, st, cx, y, cw);
                    y = crate::data_entry_ui::draw_pinned_sites_card(self, st, cx, y, cw);
                }
                NavTab::Profiles => {
                    y = crate::studio_ui::draw_profiles_and_suite_overview(self, st, cx, y, cw);
                    y = crate::workspace_ui::draw_window_layouts_card(self, st, cx, y, cw);
                }
                NavTab::Identity => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 178.0 };
                    self.draw_card(c1, "Display Name & Confidence Ring");

                    // Display Name box (click to type)
                    self.draw_text("Segoe UI Variable Text", "Display Name", D2D_RECT_F { left: cx + 18.0, top: y + 40.0, right: cx + 220.0, bottom: y + 58.0 }, 12.0, 1, 0, c(0xF1F5F9, 1.0));
                    let name_rc = D2D_RECT_F { left: cx + 18.0, top: y + 62.0, right: cx + cw - 208.0, bottom: y + 96.0 };
                    st.hits.push(HitBox { rect: name_rc, action: Action::FocusNameInput });
                    if let (Ok(bg), Ok(bd)) = (
                        self.rt.CreateSolidColorBrush(&c(0x18181C, 1.0), None),
                        self.rt.CreateSolidColorBrush(&c(if st.editing == EditingField::Name { 0x0A84FF } else { 0x3A3A3F }, 0.9), None),
                    ) {
                        let rr = D2D1_ROUNDED_RECT { rect: name_rc, radiusX: 8.0, radiusY: 8.0 };
                        self.rt.FillRoundedRectangle(&rr, &bg);
                        self.rt.DrawRoundedRectangle(&rr, &bd, if st.editing == EditingField::Name { 1.5 } else { 1.0 }, None);
                    }
                    let name_disp = if st.editing == EditingField::Name {
                        format!("{}|", s.display_name)
                    } else {
                        s.display_name.clone()
                    };
                    self.draw_text("Segoe UI Variable Text", &name_disp, D2D_RECT_F { left: name_rc.left + 12.0, right: name_rc.right - 12.0, ..name_rc }, 13.0, 1, 0, c(0xF1F5F9, 1.0));

                    // Upload Custom Portrait button
                    let up_rc = D2D_RECT_F { left: cx + cw - 196.0, top: y + 62.0, right: cx + cw - 18.0, bottom: y + 96.0 };
                    let h_up = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: up_rc, action: Action::UploadCustomAvatar });
                    self.draw_btn(up_rc, "Upload Custom Photo", true, h_up);

                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 108.0, cw - 36.0, "Confidence Halo Ring", &[
                        ("Cyan", s.avatar_ring_hex == "#22D3EE", Action::SetRingColor("#22D3EE")),
                        ("Cobalt", s.avatar_ring_hex == "#1D63FF", Action::SetRingColor("#1D63FF")),
                        ("Emerald", s.avatar_ring_hex == "#22C55E", Action::SetRingColor("#22C55E")),
                        ("Amber", s.avatar_ring_hex == "#F59E0B", Action::SetRingColor("#F59E0B")),
                        ("Ringless", s.avatar_ring_hex == "transparent", Action::SetRingColor("transparent")),
                    ]);
                    y += 192.0;

                    let filtered_indices: Vec<usize> = AVATARS
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| match st.avatar_filter {
                            1 => a.group == AvatarGroup::Boy,
                            2 => a.group == AvatarGroup::Girl,
                            _ => true,
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let extra_custom = if self.custom_avatar_bmp.is_some() && st.avatar_filter == 0 { 1 } else { 0 };
                    let total_cards = filtered_indices.len() + extra_custom;
                    let cols = 6usize;
                    let rows = (total_cards + cols - 1) / cols;
                    let c2_h = 110.0 + (rows as f32) * 88.0;
                    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + c2_h };
                    self.draw_card(c2, "Companion Faces");

                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 40.0, 340.0, "Filter", &[
                        ("All (26)", st.avatar_filter == 0, Action::SetAvatarFilter(0)),
                        ("Boys (16)", st.avatar_filter == 1, Action::SetAvatarFilter(1)),
                        ("Girls (10)", st.avatar_filter == 2, Action::SetAvatarFilter(2)),
                    ]);

                    let card_gap = 10.0;
                    let card_w = (cw - 36.0 - card_gap * (cols as f32 - 1.0)) / cols as f32;
                    let grid_y0 = y + 106.0;

                    if extra_custom == 1 {
                        let rc = D2D_RECT_F { left: cx + 18.0, top: grid_y0, right: cx + 18.0 + card_w, bottom: grid_y0 + 80.0 };
                        let active = s.avatar_id.eq_ignore_ascii_case("custom");
                        st.hits.push(HitBox { rect: rc, action: Action::SelectCustomAvatar });
                        if let (Ok(bg), Ok(bd)) = (
                            self.rt.CreateSolidColorBrush(&c(if active { 0x0A84FF } else { 0x18181C }, if active { 0.24 } else { 1.0 }), None),
                            self.rt.CreateSolidColorBrush(&c(if active { 0x0A84FF } else { 0x3A3A3F }, 0.8), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 10.0, radiusY: 10.0 };
                            self.rt.FillRoundedRectangle(&rr, &bg);
                            self.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.5 } else { 1.0 }, None);
                        }
                        if let Some(ref bmp) = self.custom_avatar_bmp {
                            let ax = rc.left + (card_w - 42.0) * 0.5;
                            self.rt.DrawBitmap(bmp, Some(&D2D_RECT_F { left: ax, top: rc.top + 8.0, right: ax + 42.0, bottom: rc.top + 50.0 }), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        }
                        self.draw_text("Segoe UI Variable Text", "Custom", D2D_RECT_F { left: rc.left + 4.0, top: rc.top + 54.0, right: rc.right - 4.0, bottom: rc.bottom - 4.0 }, 10.5, 1, 1, c(0xF1F5F9, 1.0));
                    }

                    for (pos, &av_idx) in filtered_indices.iter().enumerate() {
                        let slot = pos + extra_custom;
                        let r_i = slot / cols;
                        let c_i = slot % cols;
                        let ax0 = cx + 18.0 + (c_i as f32) * (card_w + card_gap);
                        let ay0 = grid_y0 + (r_i as f32) * 88.0;
                        let rc = D2D_RECT_F { left: ax0, top: ay0, right: ax0 + card_w, bottom: ay0 + 80.0 };
                        let av = &AVATARS[av_idx];
                        let active = s.avatar_id.eq_ignore_ascii_case(av.id);
                        st.hits.push(HitBox { rect: rc, action: Action::SelectAvatar(av_idx) });
                        if let (Ok(bg), Ok(bd)) = (
                            self.rt.CreateSolidColorBrush(&c(if active { 0x0A84FF } else { 0x18181C }, if active { 0.24 } else { 1.0 }), None),
                            self.rt.CreateSolidColorBrush(&c(if active { 0x0A84FF } else { 0x3A3A3F }, 0.8), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 10.0, radiusY: 10.0 };
                            self.rt.FillRoundedRectangle(&rr, &bg);
                            self.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.5 } else { 1.0 }, None);
                        }
                        if let Some((_, bmp)) = self.avatar_bmps.get(av_idx) {
                            let bx = rc.left + (card_w - 42.0) * 0.5;
                            self.rt.DrawBitmap(bmp, Some(&D2D_RECT_F { left: bx, top: rc.top + 8.0, right: bx + 42.0, bottom: rc.top + 50.0 }), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        }
                        self.draw_text("Segoe UI Variable Text", av.label, D2D_RECT_F { left: rc.left + 4.0, top: rc.top + 54.0, right: rc.right - 4.0, bottom: rc.bottom - 4.0 }, 10.0, 1, 1, c(0xCBD5E1, 1.0));
                    }
                    y += c2_h + 16.0;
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
                        ("Ultra-Slim Line", s.shape_style == ShapeStyle::Line, Action::SetShape(ShapeStyle::Line)),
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

                    let c3 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 240.0 };
                    self.draw_card(c3, "Spring Physics & Refresh Pacing");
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

                    let c4 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 362.0 };
                    self.draw_card(c4, "Media Scrubber, Cassette Deck & Audio Spectrum");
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
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 218.0, cw - 36.0, "Live Synced Lyrics (LRC)", "Fetch and highlight time-synced lyrics on the media card", s.synced_lyrics_enabled, "synced_lyrics_enabled");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 262.0, cw - 36.0, "Inline Media Volume Slider", "Adjust system audio level directly inside the expanded media card", s.inline_media_volume, "inline_media_volume");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 306.0, cw - 36.0, "Retro Cassette Deck View", "Spinning dual-reel cassette visual on Music page", s.retro_cassette_mode, "retro_cassette_mode");
                    y += 378.0;
                }
                NavTab::Themes => {
                    self.draw_preview_stage(cx, y, cw, s);
                    y += 140.0;

                    // Adaptive Color Extraction & Glass Polarity Bar
                    let (wp_bg, wp_acc) = wallpapers::extract_wallpaper_accent_hex(&s.active_wallpaper_id);
                    let ec = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 132.0 };
                    self.draw_card(ec, "Adaptive Color Extraction & Notch Polarity");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw * 0.56, "Porcelain Light Notch Mode", "Switch expanded & resting glass polarity between Light and Dark", s.notch_light_mode, "notch_light_mode");
                    let ext_rc = D2D_RECT_F { left: cx + cw * 0.60, top: y + 44.0, right: cx + cw - 18.0, bottom: y + 80.0 };
                    let h_ext = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: ext_rc, action: Action::ExtractWallpaperAccent });
                    self.draw_btn(ext_rc, &format!("Extract Wallpaper Accent ({})", wp_acc), true, h_ext);
                    self.draw_text(
                        "Segoe UI Variable Text",
                        &format!("Active Accent: {}  |  Wallpaper Base: {}  |  Mode: {:?}", s.custom_accent_hex, wp_bg, s.accent_mode),
                        D2D_RECT_F { left: cx + 18.0, top: y + 92.0, right: cx + cw - 18.0, bottom: y + 120.0 },
                        11.2,
                        0,
                        0,
                        c(0x98989D, 1.0),
                    );
                    y += 148.0;

                    let cols = 7usize;
                    let t_rows = (THEME_PALETTES.len() + cols - 1) / cols;
                    let tc_h = 56.0 + (t_rows as f32) * 72.0;
                    let tc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + tc_h };
                    self.draw_card(tc, &format!("{} Liquid Glass & Control Center Color Themes", THEME_PALETTES.len()));
                    let gap = 8.0;
                    let tw = (cw - 36.0 - gap * (cols as f32 - 1.0)) / cols as f32;
                    for (idx, p) in THEME_PALETTES.iter().enumerate() {
                        let r = idx / cols;
                        let col = idx % cols;
                        let tx = cx + 18.0 + (col as f32) * (tw + gap);
                        let ty = y + 44.0 + (r as f32) * 72.0;
                        let trc = D2D_RECT_F { left: tx, top: ty, right: tx + tw, bottom: ty + 64.0 };
                        let active = s.theme_preset.eq_ignore_ascii_case(p.id);
                        st.hits.push(HitBox { rect: trc, action: Action::SelectTheme(idx) });
                        if let (Ok(bg), Ok(bd)) = (
                            self.rt.CreateSolidColorBrush(&c(0x18181D, 1.0), None),
                            self.rt.CreateSolidColorBrush(&c(if active { 0xF5F5F7 } else { 0x3A3A3F }, if active { 1.0 } else { 0.45 }), None),
                        ) {
                            let rr = D2D1_ROUNDED_RECT { rect: trc, radiusX: 10.0, radiusY: 10.0 };
                            self.rt.FillRoundedRectangle(&rr, &bg);
                            self.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.5 } else { 1.0 }, None);
                        }
                        let sw_w = (tw - 24.0) / 3.0;
                        for (si, hex) in [p.bg_hex, p.border_hex, p.accent_hex].iter().enumerate() {
                            let col_val = RgbaColor::from_hex(hex, RgbaColor::new(0.1, 0.1, 0.1, 1.0));
                            if let Ok(sbr) = self.rt.CreateSolidColorBrush(&rgba_to_d2d(col_val, 1.0), None) {
                                let sx0 = tx + 8.0 + (si as f32) * (sw_w + 4.0);
                                self.rt.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: D2D_RECT_F { left: sx0, top: ty + 9.0, right: sx0 + sw_w, bottom: ty + 22.0 },
                                        radiusX: 4.0,
                                        radiusY: 4.0,
                                    },
                                    &sbr,
                                );
                            }
                        }
                        self.draw_text("Segoe UI Variable Text", p.name, D2D_RECT_F { left: tx + 6.0, top: ty + 28.0, right: tx + tw - 6.0, bottom: ty + 58.0 }, 10.2, if active { 2 } else { 1 }, 0, c(0xF1F5F9, 1.0));
                    }
                    y += tc_h + 16.0;

                    let mc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 506.0 };
                    self.draw_card(mc, "Optical Glass Depth, Refraction & Auto-Sunset");
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 44.0, cw - 36.0, "Accent Source", &[
                        ("Auto (Media + Theme)", s.accent_mode == AccentMode::Auto, Action::SetAccentMode(AccentMode::Auto)),
                        ("Cobalt System", s.accent_mode == AccentMode::System, Action::SetAccentMode(AccentMode::System)),
                        ("Theme Hex", s.accent_mode == AccentMode::Custom, Action::SetAccentMode(AccentMode::Custom)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 108.0, cw - 36.0, "Optical Glass Backdrop", &[
                        ("Liquid Glass", s.backdrop_material == BackdropMaterial::LiquidGlass, Action::SetBackdrop(BackdropMaterial::LiquidGlass)),
                        ("Acrylic", s.backdrop_material == BackdropMaterial::Acrylic, Action::SetBackdrop(BackdropMaterial::Acrylic)),
                        ("DWM Blur", s.backdrop_material == BackdropMaterial::Blur, Action::SetBackdrop(BackdropMaterial::Blur)),
                        ("Solid", s.backdrop_material == BackdropMaterial::None, Action::SetBackdrop(BackdropMaterial::None)),
                    ]);
                    self.draw_chip_group(&mut st.hits, cx + 18.0, y + 172.0, cw - 36.0, "Edge Lighting", &[
                        ("Off", s.edge_light_mode == EdgeLightMode::Off, Action::SetEdgeLight(EdgeLightMode::Off)),
                        ("Comet", s.edge_light_mode == EdgeLightMode::Comet, Action::SetEdgeLight(EdgeLightMode::Comet)),
                        ("Twin Comets", s.edge_light_mode == EdgeLightMode::TwinComets, Action::SetEdgeLight(EdgeLightMode::TwinComets)),
                        ("Breathe", s.edge_light_mode == EdgeLightMode::Breathe, Action::SetEdgeLight(EdgeLightMode::Breathe)),
                        ("Audio Pulse", s.edge_light_mode == EdgeLightMode::AudioPulse, Action::SetEdgeLight(EdgeLightMode::AudioPulse)),
                    ]);
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 238.0, cw - 36.0, "Glass Transparency", &format!("{:.0}%", s.pill_opacity * 100.0), s.pill_opacity, 0.4, 1.0, "pill_opacity");
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 288.0, cw - 36.0, "Liquid Rim Refraction", &format!("{:.2}x", s.glass_refraction), s.glass_refraction, 0.2, 2.0, "glass_refraction");
                    self.draw_slider(&mut st.hits, cx + 18.0, y + 338.0, cw - 36.0, "Accent Bloom", &format!("{:.1}x", s.accent_bloom), s.accent_bloom, 0.0, 2.0, "accent_bloom");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 394.0, cw - 36.0, "Drop Shadow", "Soft layered elevation shadow below the notch", s.drop_shadow, "drop_shadow");
                    self.draw_toggle(&mut st.hits, cx + 18.0, y + 440.0, cw - 36.0, "Auto-Sunset Light / Dark Theme", "Switch cleanly between Porcelain Daylight and Midnight Glass at sunset", s.auto_sunset_theme, "auto_sunset_theme");
                    y += 522.0;
                    y = crate::studio_ui::draw_wallpaper_gallery_card(self, st, cx, y, cw);
                }
                NavTab::Modules => {
                    let s = st.settings.clone();
                    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 840.0 };
                    self.draw_card(c1, "Active Windows Modules & Desktop Suite");
                    let mods: &[(&str, &str, bool, &'static str)] = &[
                        ("Media Player & Source Dock", "SMTC controls, artwork, and session switching", s.media, "media"),
                        ("Auto-Expand New Media", "Expand briefly when playback begins", s.media_auto_expand, "media_auto_expand"),
                        ("Volume & Mute HUD", "Live volume bar on hardware or shortcut changes", s.volume, "volume"),
                        ("Battery & Charging Alerts", "AC plug events and low-battery warnings", s.battery, "battery"),
                        ("Bluetooth Connection HUD", "Show paired device connection changes", s.bluetooth_indicator, "bluetooth_indicator"),
                        ("Windows Notifications", "Mirror incoming Windows toast alerts inside notch", s.notifications, "notifications"),
                        ("Respect Do Not Disturb", "Suppress notification banners during Focus Assist", s.notification_respect_dnd, "notification_respect_dnd"),
                        ("Clipboard Vault", "Record copied text, links, and images safely", s.clipboard, "clipboard"),
                        ("Drag-to-Top Auto-Wake", "Open File Shelf when dragging a file to the top edge", s.drag_to_wake_shelf, "drag_to_wake_shelf"),
                        ("Screen-Share Privacy Shield", "Exclude private popups during screen capture", s.privacy_shield, "privacy_shield"),
                        ("Auto-Slim in Games", "Switch to thin Line shape during fullscreen games", s.auto_profile_games, "auto_profile_games"),
                        ("Hardware Telemetry & Screen Time", "Track CPU, RAM, Wi-Fi speed, and hourly timeline", s.hardware_monitor, "hardware_monitor"),
                        ("Quick Hardware Controls", "Show Wi-Fi, Bluetooth, Night Light, and Brightness in System tab", s.quick_controls_enabled, "quick_controls_enabled"),
                        ("Launcher 10 Recents (Ctrl+Alt+Space)", "Display 10 most recently launched apps on empty search", s.launcher_show_recents, "launcher_show_recents"),
                        ("Spotlight Search (Alt+Space)", "Enable Alt+Space quick launcher, math, and web search", s.spotlight_enabled, "spotlight_enabled"),
                        ("Coffee Keep-Awake", "Prevent Windows display and sleep timeout while active", s.keep_awake_enabled, "keep_awake_enabled"),
                        ("Show Download Speed on Resting Pill", "Display live download speed next to the clock", s.show_speed_in_pill, "show_speed_in_pill"),
                        ("Mic & Camera Privacy Dots", "Bold Red Mic and Green Camera conferencing indicators", s.privacy_dots, "privacy_dots"),
                        (
                            "Check for Updates Automatically",
                            if st.store_packaged {
                                "Updates are delivered automatically by Microsoft Store"
                            } else {
                                "Notify in-app when a new release is published"
                            },
                            !st.store_packaged && s.auto_check_updates,
                            "auto_check_updates",
                        ),
                    ];
                    for (i, (t, h, v, k)) in mods.iter().enumerate() {
                        self.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0 + (i as f32) * 41.5, cw - 36.0, t, h, *v, k);
                    }
                    y += 856.0;

                    let tools_card = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 184.0 };
                    self.draw_card(tools_card, "Pro Desktop Suite Tools & 15 Built-In Shortcuts");
                    let sc_btns: &[(&str, u8)] = &[
                        ("Screen OCR (Ctrl+Alt+T)", 0),
                        ("Color Picker (Ctrl+Alt+P)", 1),
                        ("QR Studio (Ctrl+Alt+Q)", 3),
                        ("Voice Memo (Ctrl+Alt+M)", 4),
                        ("Apps Launchpad", 7),
                        ("Tile Windows (Ctrl+Alt+R)", 8),
                    ];
                    let sbw = (cw - 36.0 - 16.0) / 3.0;
                    for (i, &(lbl, cmd)) in sc_btns.iter().enumerate() {
                        let r = i / 3;
                        let col = i % 3;
                        let rc = D2D_RECT_F { left: cx + 18.0 + (col as f32) * (sbw + 8.0), top: y + 44.0 + (r as f32) * 40.0, right: cx + 18.0 + (col as f32) * (sbw + 8.0) + sbw, bottom: y + 76.0 + (r as f32) * 40.0 };
                        let hov = st.hovered_idx == Some(st.hits.len());
                        st.hits.push(HitBox { rect: rc, action: Action::RunStudioTool(cmd) });
                        self.draw_btn(rc, lbl, false, hov);
                    }
                    self.draw_text("Segoe UI Variable Text", "Also active: Tile Half (Ctrl+Alt+Left/Right), Fill (Ctrl+Alt+Enter), Mission Control (Ctrl+Alt+Up), Shot (Ctrl+Shift+3/4/5)", D2D_RECT_F { left: cx + 18.0, top: y + 132.0, right: cx + cw - 18.0, bottom: y + 174.0 }, 11.2, 0, 0, c(0x98989D, 1.0));
                    y += 200.0;

                    let mod_count = s.module_order.len();
                    let order_h = 58.0 + (mod_count as f32) * 38.0;
                    let c_ord = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + order_h };
                    self.draw_card(c_ord, "Expanded Notch Tab Order");
                    for (i, mod_id) in s.module_order.iter().enumerate() {
                        let ry = y + 44.0 + (i as f32) * 38.0;
                        let lbl = match mod_id.as_str() {
                            "overview" => "Overview",
                            "shelf" => "File Shelf",
                            "clipboard" => "Clipboard",
                            "focus" => "Focus & Checklist",
                            "system" => "System & Speed",
                            _ => mod_id.as_str(),
                        };
                        let enabled = !s.disabled_modules.iter().any(|d| d == mod_id);
                        self.draw_text("Segoe UI Variable Text", &format!("{}. {}", i + 1, lbl), D2D_RECT_F { left: cx + 22.0, top: ry, right: cx + cw - 230.0, bottom: ry + 30.0 }, 12.5, 1, 0, c(0xF1F5F9, 1.0));
                        let up_rc = D2D_RECT_F { left: cx + cw - 210.0, top: ry + 2.0, right: cx + cw - 154.0, bottom: ry + 28.0 };
                        let dn_rc = D2D_RECT_F { left: cx + cw - 148.0, top: ry + 2.0, right: cx + cw - 86.0, bottom: ry + 28.0 };
                        let tg_rc = D2D_RECT_F { left: cx + cw - 80.0, top: ry + 2.0, right: cx + cw - 18.0, bottom: ry + 28.0 };
                        let h_up = st.hovered_idx == Some(st.hits.len());
                        st.hits.push(HitBox { rect: up_rc, action: Action::MoveModule(i, -1) });
                        self.draw_btn(up_rc, "Up", false, h_up);
                        let h_dn = st.hovered_idx == Some(st.hits.len());
                        st.hits.push(HitBox { rect: dn_rc, action: Action::MoveModule(i, 1) });
                        self.draw_btn(dn_rc, "Down", false, h_dn);
                        let h_tg = st.hovered_idx == Some(st.hits.len());
                        st.hits.push(HitBox { rect: tg_rc, action: Action::ToggleModuleEnabled(i) });
                        self.draw_btn(tg_rc, if enabled { "ON" } else { "OFF" }, enabled, h_tg);
                    }
                    y += order_h + 16.0;

                    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 390.0 };
                    self.draw_card(c2, "Interaction, Clock, Shortcuts & Saved Data");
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
                    let (clip_n, shelf_n, note_n) = st.saved_counts;
                    self.draw_text("Segoe UI Variable Text", &format!("Saved Data: {} clipboard items, {} parked files, {} notes", clip_n, shelf_n, note_n), D2D_RECT_F { left: cx + 18.0, top: y + 324.0, right: cx + cw - 150.0, bottom: y + 358.0 }, 12.0, 0, 0, c(0x98989D, 1.0));
                    let clr_rc = D2D_RECT_F { left: cx + cw - 140.0, top: y + 324.0, right: cx + cw - 18.0, bottom: y + 358.0 };
                    let h_clr = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: clr_rc, action: Action::ClearSavedItems });
                    self.draw_btn(clr_rc, "Clear Items", false, h_clr);
                    y += 406.0;
                }
                NavTab::About => {
                    let hero = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 216.0 };
                    self.draw_card(hero, "");
                    self.fill_glow(cx + cw * 0.5, y + 64.0, 140.0, 72.0, c(0x0EA5E9, 0.18));
                    if let Some(ref icon) = self.icon_bmp {
                        let icx = cx + (cw - 76.0) * 0.5;
                        self.rt.DrawBitmap(
                            icon,
                            Some(&D2D_RECT_F { left: icx, top: y + 24.0, right: icx + 76.0, bottom: y + 100.0 }),
                            1.0,
                            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                            None,
                        );
                    }
                    self.draw_text("Segoe UI Variable Display", &format!("LUMORA ISLAND  v{}", PRODUCT_VERSION), D2D_RECT_F { left: cx, top: y + 112.0, right: cx + cw, bottom: y + 138.0 }, 17.5, 2, 1, c(0xF5F5F7, 1.0));
                    self.draw_text("Segoe UI Variable Text", PRODUCT_TAGLINE, D2D_RECT_F { left: cx, top: y + 142.0, right: cx + cw, bottom: y + 166.0 }, 12.5, 2, 1, c(0xAEAEB2, 0.96));
                    self.draw_text("Segoe UI Variable Text", &format!("{} ({})  ·  Release CLI: .\\release current", STUDIO_NAME, STUDIO_TAGLINE), D2D_RECT_F { left: cx, top: y + 170.0, right: cx + cw, bottom: y + 196.0 }, 11.2, 0, 1, c(0x98989D, 1.0));
                    y += 232.0;

                    let act_card = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 162.0 };
                    self.draw_card(act_card, "Updates & Data");

                    let upd_btn = D2D_RECT_F { left: cx + 18.0, top: y + 48.0, right: cx + 220.0, bottom: y + 84.0 };
                    let h_u = st.hovered_idx == Some(st.hits.len());
                    if st.store_packaged {
                        st.hits.push(HitBox { rect: upd_btn, action: Action::OpenStoreUpdates });
                        self.draw_btn(upd_btn, "Store Updates", true, h_u);
                    } else if st.pending_update.is_some() {
                        st.hits.push(HitBox { rect: upd_btn, action: Action::InstallFoundUpdate });
                        self.draw_btn(upd_btn, "Download Now", true, h_u);
                    } else {
                        st.hits.push(HitBox { rect: upd_btn, action: Action::CheckForUpdates });
                        self.draw_btn(upd_btn, "Check for Updates", true, h_u);
                    }

                    let dir_btn = D2D_RECT_F { left: cx + 232.0, top: y + 48.0, right: cx + 412.0, bottom: y + 84.0 };
                    let h_d = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: dir_btn, action: Action::OpenDataFolder });
                    self.draw_btn(dir_btn, "Open Data Folder", false, h_d);

                    let web_btn = D2D_RECT_F { left: cx + 424.0, top: y + 48.0, right: cx + 604.0, bottom: y + 84.0 };
                    let h_w = st.hovered_idx == Some(st.hits.len());
                    st.hits.push(HitBox { rect: web_btn, action: Action::OpenWebsite });
                    self.draw_btn(web_btn, "Official Website", false, h_w);

                    let upd_msg = if st.store_packaged {
                        format!("Microsoft Store v{} (updates flow via Microsoft Store)", PRODUCT_VERSION)
                    } else if st.update_status.is_empty() {
                        format!("Installed version v{}", PRODUCT_VERSION)
                    } else {
                        st.update_status.clone()
                    };
                    self.draw_text("Segoe UI Variable Text", &upd_msg, D2D_RECT_F { left: cx + 18.0, top: y + 98.0, right: cx + cw - 18.0, bottom: y + 124.0 }, 12.5, 1, 0, c(0xAEAEB2, 1.0));
                    self.draw_text("Segoe UI Variable Text", "Copyright 2026 CODE & CHAOS. All rights reserved.", D2D_RECT_F { left: cx + 18.0, top: y + 128.0, right: cx + cw - 18.0, bottom: y + 148.0 }, 11.0, 0, 0, c(0x64748B, 1.0));
                    y += 178.0;
                }
            }

            let content_bottom = y + st.scroll_y;
            st.max_scroll = (content_bottom - (WIN_H - 18.0)).max(0.0);
            st.scroll_y = st.scroll_y.clamp(0.0, st.max_scroll);

            self.rt.PopAxisAlignedClip();

            if st.max_scroll > 0.0 {
                let track_h = WIN_H - 134.0;
                let ratio = (track_h / (content_bottom - 115.0)).clamp(0.12, 0.92);
                let thumb_h = track_h * ratio;
                let thumb_y = 122.0 + (st.scroll_y / st.max_scroll) * (track_h - thumb_h);
                if let Ok(sbr) = self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.22), None) {
                    self.rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F { left: WIN_W - 9.0, top: thumb_y, right: WIN_W - 4.0, bottom: thumb_y + thumb_h },
                            radiusX: 2.5,
                            radiusY: 2.5,
                        },
                        &sbr,
                    );
                }
            }

            if let Ok(frame_bd) = self.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.14), None) {
                self.rt.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: 0.75, top: 0.75, right: WIN_W - 0.75, bottom: WIN_H - 0.75 },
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
            if !self.did_first_trim {
                self.did_first_trim = true;
                trim_control_working_set();
            }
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
        "glass_refraction" => st.settings.glass_refraction = (val * 20.0).round() / 20.0,
        _ => {}
    }
}

fn apply_action(
    hwnd: HWND,
    st_arc: &Arc<Mutex<ControlState>>,
    ui: &mut ControlUi,
    st: &mut ControlState,
    act: Action,
    x_dip: f32,
    rect: D2D_RECT_F,
) {
    let mut save = false;
    match act {
        Action::Minimize => unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        },
        Action::Close => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        Action::SetSurfaceMode(mode) => {
            if st.surface_mode != mode {
                st.surface_mode = mode;
                st.scroll_y = 0.0;
                st.editing = EditingField::None;
                st.tab = match mode {
                    SurfaceMode::Notch => NavTab::Overview,
                    SurfaceMode::Themes => NavTab::Themes,
                };
                if mode != SurfaceMode::Themes {
                    ui.wall_bmps.clear();
                    trim_control_working_set();
                }
            }
        }
        Action::SelectTab(t) => {
            if st.tab != t {
                if t != NavTab::Identity && !ui.avatar_bmps.is_empty() {
                    ui.avatar_bmps.clear();
                    trim_control_working_set();
                }
                if t != NavTab::Themes && !ui.wall_bmps.is_empty() {
                    ui.wall_bmps.clear();
                    trim_control_working_set();
                }
                st.tab = t;
                st.scroll_y = 0.0;
                st.editing = EditingField::None;
            }
        }
        Action::ToggleNotchVisibility => ipc::signal_toggle_visibility(),
        Action::RestartOverlay => {
            let arc = Arc::clone(st_arc);
            let hwnd_raw = hwnd.0 as isize;
            std::thread::spawn(move || {
                let _ = std::process::Command::new("taskkill")
                    .args(["/IM", "lumora-overlay.exe", "/F"])
                    .creation_flags(0x0800_0000)
                    .output();
                std::thread::sleep(std::time::Duration::from_millis(160));
                spawn_overlay_process();
                let online = ipc::is_overlay_running();
                let mut g = arc.lock().unwrap();
                g.overlay_online = online;
                unsafe {
                    let _ = InvalidateRect(HWND(hwnd_raw as *mut std::ffi::c_void), None, false);
                }
            });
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
                "hardware_monitor" => {
                    st.settings.hardware_monitor = !st.settings.hardware_monitor;
                    st.settings.screen_time_enabled = st.settings.hardware_monitor;
                }
                "privacy_dots" => st.settings.privacy_dots = !st.settings.privacy_dots,
                "always_on_top" => st.settings.always_on_top = !st.settings.always_on_top,
                "expand_on_hover" => st.settings.expand_on_hover = !st.settings.expand_on_hover,
                "show_seconds" => st.settings.show_seconds = !st.settings.show_seconds,
                "drag_to_wake_shelf" => st.settings.drag_to_wake_shelf = !st.settings.drag_to_wake_shelf,
                "privacy_shield" => st.settings.privacy_shield = !st.settings.privacy_shield,
                "auto_profile_games" => st.settings.auto_profile_games = !st.settings.auto_profile_games,
                "auto_slim_maximized" => st.settings.auto_slim_maximized = !st.settings.auto_slim_maximized,
                "synced_lyrics_enabled" => st.settings.synced_lyrics_enabled = !st.settings.synced_lyrics_enabled,
                "inline_media_volume" => st.settings.inline_media_volume = !st.settings.inline_media_volume,
                "quick_controls_enabled" => st.settings.quick_controls_enabled = !st.settings.quick_controls_enabled,
                "calendar_enabled" => st.settings.calendar_enabled = !st.settings.calendar_enabled,
                "launcher_show_recents" => st.settings.launcher_show_recents = !st.settings.launcher_show_recents,
                "auto_sunset_theme" => st.settings.auto_sunset_theme = !st.settings.auto_sunset_theme,
                "prayer_enabled" => st.settings.prayer_enabled = !st.settings.prayer_enabled,
                "spotlight_enabled" => st.settings.spotlight_enabled = !st.settings.spotlight_enabled,
                "keep_awake_enabled" => {
                    st.settings.keep_awake_enabled = !st.settings.keep_awake_enabled;
                    lumora_overlay::desktop_tools::apply_keep_awake(st.settings.keep_awake_enabled);
                }
                "show_speed_in_pill" => st.settings.show_speed_in_pill = !st.settings.show_speed_in_pill,
                "tray_dock_enabled" => st.settings.tray_dock_enabled = !st.settings.tray_dock_enabled,
                "quick_actions_enabled" => st.settings.quick_actions_enabled = !st.settings.quick_actions_enabled,
                "auto_check_updates" => {
                    if !st.store_packaged {
                        st.settings.auto_check_updates = !st.settings.auto_check_updates;
                    }
                }
                "home_work_mode" => st.settings.home_work_mode = !st.settings.home_work_mode,
                "retro_cassette_mode" => st.settings.retro_cassette_mode = !st.settings.retro_cassette_mode,
                "notch_light_mode" => st.settings.notch_light_mode = !st.settings.notch_light_mode,
                "notch_open_last_page" => st.settings.notch_open_last_page = !st.settings.notch_open_last_page,
                "accent_from_wallpaper" => st.settings.accent_from_wallpaper = !st.settings.accent_from_wallpaper,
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
        Action::SetEdgeLight(v) => {
            st.settings.edge_light_mode = v;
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
        Action::SelectAvatar(idx) => {
            if let Some(av) = AVATARS.get(idx) {
                st.settings.avatar_id = av.id.to_string();
                save = true;
            }
        }
        Action::SelectCustomAvatar => {
            st.settings.avatar_id = "custom".to_string();
            save = true;
        }
        Action::UploadCustomAvatar => {
            if let Some(path) = identity_ui::pick_portrait_image() {
                if let Ok(png) = identity_ui::crop_portrait_to_circle_png(&path) {
                    if storage::save_custom_avatar_png(&png).is_ok() {
                        ui.custom_avatar_bmp = decode_png(&ui.rt, &png);
                        st.settings.avatar_id = "custom".to_string();
                        save = true;
                    }
                }
            }
        }
        Action::SetAvatarFilter(f) => {
            st.avatar_filter = f;
        }
        Action::SetRingColor(hex) => {
            st.settings.avatar_ring_hex = hex.to_string();
            save = true;
        }
        Action::SelectProfile(idx) => {
            if let Some(prof) = widgets::DESKTOP_PROFILES.get(idx) {
                st.settings.active_profile = prof.id.to_string();
                st.settings.apply_theme_preset(prof.material_id);
                st.settings.notch_bento_widgets = prof.bento_widgets.iter().map(|s| s.to_string()).collect();
                save = true;
            }
        }
        Action::SelectWallpaper(idx) => {
            if let Some(wp) = wallpapers::WALLPAPERS.get(idx) {
                let paths = wallpapers::ensure_bundled_wallpapers();
                if let Some(p) = paths.get(idx) {
                    wallpapers::apply_desktop_wallpaper(p);
                }
                st.settings.active_wallpaper_id = wp.id.to_string();
                if st.settings.accent_from_wallpaper {
                    let (_bg, acc) = wallpapers::extract_wallpaper_accent_hex(wp.id);
                    st.settings.custom_accent_hex = acc.to_string();
                }
                save = true;
            }
        }
        Action::ShuffleWallpaper => {
            let cur = st.settings.active_wallpaper_id.clone();
            let idx = wallpapers::WALLPAPERS.iter().position(|w| w.id == cur).map(|i| (i + 1) % wallpapers::WALLPAPERS.len()).unwrap_or(0);
            if let Some(wp) = wallpapers::WALLPAPERS.get(idx) {
                let paths = wallpapers::ensure_bundled_wallpapers();
                if let Some(p) = paths.get(idx) {
                    wallpapers::apply_desktop_wallpaper(p);
                }
                st.settings.active_wallpaper_id = wp.id.to_string();
                if st.settings.accent_from_wallpaper {
                    let (_bg, acc) = wallpapers::extract_wallpaper_accent_hex(wp.id);
                    st.settings.custom_accent_hex = acc.to_string();
                }
                save = true;
            }
        }
        Action::SetWidgetCat(val) => {
            st.widget_cat_filter = val;
            st.scroll_y = 0.0;
        }
        Action::ToggleNotchWidget(idx) => {
            if let Some(w) = widgets::WIDGET_CATALOG.get(idx) {
                if let Some(pos) = st.settings.notch_bento_widgets.iter().position(|x| x == w.id) {
                    st.settings.notch_bento_widgets.remove(pos);
                } else {
                    if st.settings.notch_bento_widgets.len() >= 10 {
                        st.settings.notch_bento_widgets.remove(0);
                    }
                    st.settings.notch_bento_widgets.push(w.id.to_string());
                }
                save = true;
            }
        }
        Action::SaveWindowLayoutNow => {
            lumora_overlay::desktop_tools::capture_current_window_layout("Workspace");
            st.user_data = storage::load_user_data();
        }
        Action::RestoreWindowLayout(idx) => {
            if let Some(preset) = st.user_data.window_layouts.get(idx) {
                lumora_overlay::desktop_tools::restore_window_layout(preset);
            }
        }
        Action::DeleteWindowLayout(id) => {
            let _ = storage::delete_window_layout_preset(id);
            st.user_data = storage::load_user_data();
        }
        Action::SelectPrayerCity(idx) => {
            if let Some(p) = prayer::PRAYER_CITIES.get(idx) {
                st.settings.prayer_enabled = true;
                st.settings.prayer_city = p.name.to_string();
                st.settings.prayer_lat = p.lat;
                st.settings.prayer_lon = p.lon;
                st.settings.prayer_tz_hours = p.tz_hours;
                save = true;
            }
        }
        Action::ClearPrayerCity => {
            st.settings.prayer_enabled = false;
            st.settings.prayer_city.clear();
            st.settings.prayer_lat = 0.0;
            st.settings.prayer_lon = 0.0;
            st.settings.prayer_tz_hours = 0.0;
            save = true;
        }
        Action::RunStudioTool(cmd) => match cmd {
            0 => lumora_overlay::desktop_tools::run_screen_ocr(),
            1 => lumora_overlay::desktop_tools::toggle_color_picker(),
            3 => lumora_overlay::desktop_tools::toggle_qr_studio(),
            4 => lumora_overlay::desktop_tools::toggle_voice_memo(),
            7 => lumora_overlay::launchpad::toggle(),
            8 => lumora_overlay::desktop_tools::tile_foreground_window(lumora_overlay::desktop_tools::TileCommand::ArrangeGrid),
            _ => {}
        },
        Action::FocusGithubInput => st.editing = EditingField::GithubUser,
        Action::FocusWeatherCityInput => st.editing = EditingField::WeatherCity,
        Action::SaveFeedHandles => {
            st.settings.github_username = st.github_draft.trim().to_string();
            let city = st.weather_draft.trim().to_string();
            st.settings.weather_city = city.clone();
            st.settings.weather_lat = 0.0;
            st.settings.weather_lon = 0.0;
            if city.is_empty() {
                st.settings.extra.remove("weather_city_user");
                let mut snap = storage::load_live_widgets_snapshot();
                live_data::refresh_weather("", 0.0, 0.0, &mut snap);
                storage::save_live_widgets_snapshot(&snap);
            } else {
                st.settings.extra.insert("weather_city_user".to_string(), serde_json::json!(true));
            }
            st.editing = EditingField::None;
            save = true;
        }
        Action::ClearWeatherCity => {
            st.weather_draft.clear();
            st.settings.weather_city.clear();
            st.settings.weather_lat = 0.0;
            st.settings.weather_lon = 0.0;
            st.settings.extra.remove("weather_city_user");
            let mut snap = storage::load_live_widgets_snapshot();
            live_data::refresh_weather("", 0.0, 0.0, &mut snap);
            storage::save_live_widgets_snapshot(&snap);
            st.editing = EditingField::None;
            save = true;
        }
        Action::FocusSecretTokenInput => st.editing = EditingField::SecretToken,
        Action::SelectSecretService(i) => {
            st.selected_secret_svc = i;
        }
        Action::SaveSelectedToken => {
            let svcs = ["stripe", "shopify", "lemonsqueezy", "paddle", "gumroad", "polar", "dodo", "supabase", "linear", "deepseek", "plausible", "youtube"];
            if let Some(&svc) = svcs.get(st.selected_secret_svc) {
                let _ = credentials::save_secret(svc, &st.token_draft);
                st.token_draft.clear();
                st.editing = EditingField::None;
            }
        }
        Action::FocusNameInput => {
            st.editing = if st.editing == EditingField::Name {
                EditingField::None
            } else {
                EditingField::Name
            };
        }
        Action::FocusTaskInput => {
            st.editing = EditingField::Task;
        }
        Action::AddTask => {
            let txt = st.task_draft.trim().to_string();
            if !txt.is_empty() {
                let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                let mut d = storage::load_user_data();
                d.notes.insert(
                    0,
                    NoteItem {
                        id: now_u.saturating_mul(1000).saturating_add(d.notes.len() as u64 % 999),
                        text: txt,
                        done: false,
                        created_unix: now_u,
                    },
                );
                let _ = storage::save_user_data(&d);
                st.user_data = d;
                st.task_draft.clear();
                st.editing = EditingField::None;
            }
        }
        Action::ToggleTask(id) => {
            let mut d = storage::load_user_data();
            if let Some(n) = d.notes.iter_mut().find(|x| x.id == id) {
                n.done = !n.done;
            }
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::DeleteTask(id) => {
            let mut d = storage::load_user_data();
            d.notes.retain(|n| n.id != id);
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::FocusReminderInput => {
            st.editing = EditingField::Reminder;
        }
        Action::AddReminder => {
            let txt = st.rem_draft.trim().to_string();
            if !txt.is_empty() {
                let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                let tz = reminders::local_tz_offset_secs();
                let item = reminders::parse_natural_reminder(&txt, now_u, tz);
                let _ = storage::add_reminder_item(item);
                st.user_data = storage::load_user_data();
                st.rem_draft.clear();
                st.editing = EditingField::None;
            }
        }
        Action::ToggleReminder(id) => {
            let _ = storage::toggle_reminder(id);
            st.user_data = storage::load_user_data();
        }
        Action::DeleteReminder(id) => {
            let _ = storage::delete_reminder(id);
            st.user_data = storage::load_user_data();
        }
        Action::FocusQuickNoteInput => {
            st.editing = EditingField::QuickNote;
        }
        Action::AddQuickNote => {
            let txt = st.note_draft.trim().to_string();
            if !txt.is_empty() {
                let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                let title = txt.lines().next().unwrap_or("Quick Note").chars().take(42).collect();
                let _ = storage::add_quick_note(QuickNote {
                    id: now_u.saturating_mul(1000).saturating_add(st.user_data.scratch_notes.len() as u64 % 999),
                    title,
                    body: txt,
                    updated_unix: now_u,
                });
                st.user_data = storage::load_user_data();
                st.note_draft.clear();
                st.editing = EditingField::None;
            }
        }
        Action::DeleteQuickNote(id) => {
            let _ = storage::delete_quick_note(id);
            st.user_data = storage::load_user_data();
        }
        Action::FocusCalendarUrlInput => {
            st.editing = EditingField::CalendarUrl;
        }
        Action::SyncCalendarIcs => {
            let url = st.ics_draft.trim().to_string();
            st.settings.calendar_ics_url = url.clone();
            st.editing = EditingField::None;
            save = true;
            if url.is_empty() {
                let mut d = storage::load_user_data();
                d.calendar_events.clear();
                let _ = storage::save_user_data(&d);
                st.user_data = d;
                st.ics_status = "Feed URL cleared.".to_string();
            } else {
                st.ics_status = "Syncing .ics calendar...".to_string();
                let arc = Arc::clone(st_arc);
                let hwnd_raw = hwnd.0 as isize;
                std::thread::spawn(move || {
                    let msg = match updater::fetch_https_text(&url) {
                        Ok(raw) => {
                            let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                            let tz = reminders::local_tz_offset_secs();
                            let events = calendar::parse_ics_events(&raw, now_u, tz);
                            let count = events.len();
                            let mut d = storage::load_user_data();
                            d.calendar_events = events;
                            let _ = storage::save_user_data(&d);
                            if let Ok(mut guard) = arc.lock() {
                                guard.user_data = d;
                            }
                            format!("Synced {count} upcoming event(s).")
                        }
                        Err(e) => format!("Sync error: {e}"),
                    };
                    if let Ok(mut guard) = arc.lock() {
                        guard.ics_status = msg;
                    }
                    unsafe {
                        let _ = InvalidateRect(HWND(hwnd_raw as *mut std::ffi::c_void), None, false);
                    }
                });
            }
        }
        Action::ToggleClearPinned => {
            st.clear_include_pinned = !st.clear_include_pinned;
        }
        Action::ClearControlClipboard => {
            let _ = storage::clear_clipboard(st.clear_include_pinned);
            st.user_data = storage::load_user_data();
        }
        Action::PinControlClip(id) => {
            let mut d = storage::load_user_data();
            if let Some(c) = d.clipboard_items.iter_mut().find(|x| x.id == id) {
                c.pinned = !c.pinned;
            }
            d.clipboard_items.sort_by_key(|c| !c.pinned);
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::CopyControlClip(id) => {
            if let Some(c) = st.user_data.clipboard_items.iter().find(|x| x.id == id) {
                copy_text_to_clipboard(&c.text);
            }
        }
        Action::AddControlShelfFile => {
            if let Some(src) = identity_ui::pick_any_file() {
                if let Some(name) = src.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) {
                    let shelf_dir = storage::shelf_dir();
                    let _ = std::fs::create_dir_all(&shelf_dir);
                    let dst = shelf_dir.join(&name);
                    if src != dst {
                        let _ = std::fs::copy(&src, &dst);
                    }
                    let size_bytes = std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
                    let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                    let mut d = storage::load_user_data();
                    d.shelf_items.retain(|it| it.path != dst.to_string_lossy());
                    d.shelf_items.insert(
                        0,
                        ShelfItem {
                            name,
                            path: dst.to_string_lossy().to_string(),
                            size_bytes,
                            stack: "Work".to_string(),
                            added_unix: now_u,
                        },
                    );
                    let _ = storage::save_user_data(&d);
                    st.user_data = d;
                }
            }
        }
        Action::OpenShelfFolder => {
            let dir = storage::shelf_dir();
            let _ = std::fs::create_dir_all(&dir);
            identity_ui::open_folder_or_url(&dir.to_string_lossy());
        }
        Action::OpenControlShelfItem(idx) => {
            if let Some(item) = st.user_data.shelf_items.get(idx) {
                identity_ui::open_folder_or_url(&item.path);
            }
        }
        Action::RemoveControlShelfItem(idx) => {
            let mut d = storage::load_user_data();
            if idx < d.shelf_items.len() {
                d.shelf_items.remove(idx);
                let _ = storage::save_user_data(&d);
                st.user_data = d;
            }
        }
        Action::SendTestNotification => {
            let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let item = NotificationHistoryItem {
                id: now_u.saturating_mul(1000).saturating_add(1),
                app_name: "Lumora Island".to_string(),
                title: "Test Notification".to_string(),
                body: "Notifications mirror cleanly inside the notch.".to_string(),
                time_label: "Now".to_string(),
                timestamp_unix: now_u,
            };
            let _ = storage::add_notification(item);
            st.user_data = storage::load_user_data();
        }
        Action::DismissControlNotif(id) => {
            let _ = storage::dismiss_notification(id);
            st.user_data = storage::load_user_data();
        }
        Action::ClearControlNotifs => {
            let _ = storage::clear_notifications();
            st.user_data = storage::load_user_data();
        }
        Action::ToggleQuickTool(idx) => {
            let ids = ["taskmgr", "snip", "lock", "display"];
            if let Some(&id) = ids.get(idx) {
                if let Some(pos) = st.settings.enabled_quick_tools.iter().position(|x| x == id) {
                    st.settings.enabled_quick_tools.remove(pos);
                } else {
                    st.settings.enabled_quick_tools.push(id.to_string());
                }
                save = true;
            }
        }
        Action::LaunchQuickTool(cmd) => {
            run_quick_tool_ctrl(cmd);
        }
        Action::TogglePinnedTrayApp(idx) => {
            let names: Vec<String> = st.runtime.tray_apps.iter().map(|a| a.name.clone()).collect();
            if let Some(name) = names.get(idx) {
                if let Some(pos) = st
                    .settings
                    .pinned_tray_apps
                    .iter()
                    .position(|p| name.to_ascii_lowercase().contains(&p.to_ascii_lowercase()))
                {
                    st.settings.pinned_tray_apps.remove(pos);
                } else {
                    st.settings.pinned_tray_apps.push(name.clone());
                }
                save = true;
            }
        }
        Action::MoveModule(idx, dir) => {
            let target = idx as i32 + dir;
            if target >= 0 && (target as usize) < st.settings.module_order.len() {
                st.settings.module_order.swap(idx, target as usize);
                save = true;
            }
        }
        Action::ToggleModuleEnabled(idx) => {
            if let Some(mod_id) = st.settings.module_order.get(idx).cloned() {
                if let Some(pos) = st.settings.disabled_modules.iter().position(|d| *d == mod_id) {
                    st.settings.disabled_modules.remove(pos);
                } else {
                    st.settings.disabled_modules.push(mod_id);
                }
                save = true;
            }
        }
        Action::ClearSavedItems => {
            let _ = storage::selective_clear(true, true, true, false);
            st.saved_counts = (0, 0, 0);
        }
        Action::OpenDataFolder => {
            let dir = storage::settings_dir().to_string_lossy().to_string();
            identity_ui::open_folder_or_url(&dir);
        }
        Action::OpenWebsite => {
            identity_ui::open_folder_or_url(OFFICIAL_WEBSITE_URL);
        }
        Action::OpenStoreUpdates => {
            identity_ui::open_folder_or_url(STORE_PROTOCOL_URL);
        }
        Action::CheckForUpdates => {
            if st.store_packaged {
                st.update_status = "Updates are managed automatically by Microsoft Store.".to_string();
                return;
            }
            st.update_status = "Checking for updates...".to_string();
            let arc = Arc::clone(st_arc);
            let hwnd_raw = hwnd.0 as isize;
            std::thread::spawn(move || {
                let res = updater::check_latest_github_release(PRODUCT_VERSION);
                let mut guard = arc.lock().unwrap();
                match res {
                    Some(info) => {
                        guard.update_status = format!("Lumora Island v{} is ready to install.", info.version);
                        guard.pending_update = Some(info);
                    }
                    None => {
                        guard.update_status = format!("Up to date (v{}).", PRODUCT_VERSION);
                    }
                }
                unsafe {
                    let _ = InvalidateRect(HWND(hwnd_raw as *mut std::ffi::c_void), None, false);
                }
            });
        }
        Action::InstallFoundUpdate => {
            if st.store_packaged {
                return;
            }
            if let Some(info) = st.pending_update.clone() {
                let url = if st.portable {
                    info.portable_url.clone().or(info.setup_url.clone())
                } else {
                    info.setup_url.clone()
                };
                if let Some(dl) = url {
                    st.update_status = format!("Downloading v{}...", info.version);
                    let arc = Arc::clone(st_arc);
                    let hwnd_raw = hwnd.0 as isize;
                    let portable = st.portable;
                    std::thread::spawn(move || {
                        let tmp = std::env::temp_dir().join(format!("LumoraIsland-Update-{}.exe", info.version));
                        let r = updater::download_update_binary(&dl, &tmp, |got, tot| {
                            if let Some(t) = tot {
                                if t > 0 {
                                    let pct = ((got as f32 / t as f32) * 100.0).round() as i32;
                                    let mut guard = arc.lock().unwrap();
                                    guard.update_status = format!("Downloading v{}... {}%", info.version, pct);
                                }
                            }
                        });
                        match r {
                            Ok(()) => {
                                if portable {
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
                            Err(e) => {
                                let mut guard = arc.lock().unwrap();
                                guard.update_status = format!("Update failed: {e}");
                                unsafe {
                                    let _ = InvalidateRect(HWND(hwnd_raw as *mut std::ffi::c_void), None, false);
                                }
                            }
                        }
                    });
                }
            }
        }
        Action::ToggleNotchPage(idx) => {
            if let Some(&(pid, _)) = NOTCH_PAGE_SPECS.get(idx) {
                if st.settings.notch_pages_enabled.is_empty() {
                    st.settings.notch_pages_enabled = NOTCH_PAGE_SPECS.iter().map(|(id, _)| id.to_string()).collect();
                }
                if let Some(pos) = st.settings.notch_pages_enabled.iter().position(|x| x == pid) {
                    if st.settings.notch_pages_enabled.len() > 2 && pid != "home" {
                        st.settings.notch_pages_enabled.remove(pos);
                    }
                } else {
                    st.settings.notch_pages_enabled.push(pid.to_string());
                }
                save = true;
            }
        }
        Action::ExtractWallpaperAccent => {
            let (_bg, acc) = wallpapers::extract_wallpaper_accent_hex(&st.settings.active_wallpaper_id);
            st.settings.accent_from_wallpaper = true;
            st.settings.custom_accent_hex = acc.to_string();
            st.settings.accent_mode = AccentMode::Custom;
            save = true;
        }
        Action::SetWaterGoal(ml) => {
            st.settings.water_goal_ml = ml;
            let mut d = storage::load_user_data();
            d.water_log.goal_ml = ml;
            let _ = storage::save_user_data(&d);
            st.user_data = d;
            save = true;
        }
        Action::AddControlWaterMl(add) => {
            let mut d = storage::load_user_data();
            d.water_log.ml = d.water_log.ml.saturating_add(add);
            if d.water_log.date_key.is_empty() {
                d.water_log.date_key = "today".to_string();
            }
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::ResetControlWater => {
            let mut d = storage::load_user_data();
            d.water_log.ml = 0;
            d.water_log.date_key = "today".to_string();
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::SetPomodoroWorkMins(mins) => {
            st.settings.pomodoro_work_mins = mins;
            save = true;
        }
        Action::SetPomodoroBreakMins(mins) => {
            st.settings.pomodoro_break_mins = mins;
            save = true;
        }
        Action::ControlFocusCmd(cmd) => {
            let op = match cmd {
                0 => "start_work",
                1 => "start_break",
                2 => "pause",
                _ => "stop",
            };
            let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let mut d = storage::load_user_data();
            d.extra.insert("focus_cmd".to_string(), serde_json::json!({ "op": op, "ts": now_u }));
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::SetFinanceCurrency(sym) => {
            let mut d = storage::load_user_data();
            d.finance.currency_symbol = sym.to_string();
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::FocusFinBudgetInput => st.editing = EditingField::FinBudget,
        Action::SaveFinanceBudget => {
            if let Ok(val) = st.fin_budget_draft.trim().parse::<f64>() {
                let mut d = storage::load_user_data();
                d.finance.monthly_budget = val.max(0.0);
                let _ = storage::save_user_data(&d);
                st.user_data = d;
            }
            st.editing = EditingField::None;
        }
        Action::ToggleControlFinanceMode => {
            st.fin_is_income = !st.fin_is_income;
        }
        Action::FocusFinAmountInput => st.editing = EditingField::FinAmount,
        Action::FocusFinCatInput => st.editing = EditingField::FinCategory,
        Action::AddControlFinanceEntry => {
            if let Ok(amt) = st.fin_amount_draft.trim().parse::<f64>() {
                if amt > 0.0 {
                    let cat = if st.fin_cat_draft.trim().is_empty() {
                        if st.fin_is_income { "Income".to_string() } else { "Expense".to_string() }
                    } else {
                        st.fin_cat_draft.trim().to_string()
                    };
                    let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().max(1);
                    let mut d = storage::load_user_data();
                    let nid = d.finance.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                    d.finance.entries.push(FinanceEntry {
                        id: nid,
                        is_income: st.fin_is_income,
                        amount: amt,
                        category: cat,
                        account: "Main".to_string(),
                        note: String::new(),
                        date_label: "Today".to_string(),
                        timestamp_unix: now_u,
                    });
                    let _ = storage::save_user_data(&d);
                    st.user_data = d;
                    st.fin_amount_draft.clear();
                    st.fin_cat_draft.clear();
                }
            }
            st.editing = EditingField::None;
        }
        Action::DeleteControlFinanceEntry(id) => {
            let mut d = storage::load_user_data();
            d.finance.entries.retain(|e| e.id != id);
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::ClearControlFinance => {
            let mut d = storage::load_user_data();
            d.finance.entries.clear();
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::FocusCalTitleInput => st.editing = EditingField::CalTitle,
        Action::FocusCalTimeInput => st.editing = EditingField::CalTime,
        Action::AddControlCalEvent => {
            let summary = st.cal_title_draft.trim().to_string();
            if !summary.is_empty() {
                let tm = if st.cal_time_draft.trim().is_empty() {
                    "Today".to_string()
                } else {
                    st.cal_time_draft.trim().to_string()
                };
                let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                let mut d = storage::load_user_data();
                d.calendar_events.insert(0, CalendarEventItem {
                    uid: format!("manual-{now_u}-{}", d.calendar_events.len()),
                    summary,
                    time_label: tm,
                    start_unix: now_u,
                    end_unix: now_u + 1800,
                    location: String::new(),
                    all_day: false,
                });
                let _ = storage::save_user_data(&d);
                st.user_data = d;
                st.cal_title_draft.clear();
                st.cal_time_draft.clear();
                st.ics_status = "Added manual event.".to_string();
            }
            st.editing = EditingField::None;
        }
        Action::DeleteControlCalEvent(idx) => {
            let mut d = storage::load_user_data();
            if idx < d.calendar_events.len() {
                d.calendar_events.remove(idx);
                let _ = storage::save_user_data(&d);
                st.user_data = d;
            }
        }
        Action::ClearControlCalEvents => {
            let mut d = storage::load_user_data();
            d.calendar_events.clear();
            let _ = storage::save_user_data(&d);
            st.user_data = d;
            st.ics_status = "Cleared events.".to_string();
        }
        Action::ClearControlShelf => {
            let mut d = storage::load_user_data();
            d.shelf_items.clear();
            let _ = storage::save_user_data(&d);
            st.user_data = d;
        }
        Action::FocusSiteNameInput => st.editing = EditingField::SiteName,
        Action::FocusSiteUrlInput => st.editing = EditingField::SiteUrl,
        Action::AddControlSite => {
            let name = st.site_name_draft.trim().to_string();
            let mut url = st.site_url_draft.trim().to_string();
            if !name.is_empty() && !url.is_empty() {
                if !url.starts_with("http://") && !url.starts_with("https://") {
                    url = format!("https://{url}");
                }
                let mut d = storage::load_user_data();
                if d.pinned_sites.len() < 4 {
                    let nid = d.pinned_sites.iter().map(|s| s.id).max().unwrap_or(0) + 1;
                    d.pinned_sites.push(PinnedWebSite { id: nid, name, url });
                    d.extra.insert("pinned_sites_user".to_string(), serde_json::json!(true));
                    let _ = storage::save_user_data(&d);
                    st.user_data = d;
                    st.site_name_draft.clear();
                    st.site_url_draft.clear();
                }
            }
            st.editing = EditingField::None;
        }
        Action::OpenControlSite(idx) => {
            if let Some(site) = st.user_data.pinned_sites.get(idx) {
                identity_ui::open_folder_or_url(&site.url);
            }
        }
        Action::RemoveControlSite(idx) => {
            let mut d = storage::load_user_data();
            if idx < d.pinned_sites.len() {
                d.pinned_sites.remove(idx);
                d.extra.insert("pinned_sites_user".to_string(), serde_json::json!(true));
                let _ = storage::save_user_data(&d);
                st.user_data = d;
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
            if y_dip < 70.0 && x_dip > 0.0 && x_dip < WIN_W - 16.0 {
                let on_hit = ctx
                    .state
                    .try_lock()
                    .ok()
                    .map(|st| st.hits.iter().any(|h| x_dip >= h.rect.left && x_dip <= h.rect.right && y_dip >= h.rect.top && y_dip <= h.rect.bottom))
                    .unwrap_or(false);
                if !on_hit {
                    return LRESULT(HTCAPTION as isize);
                }
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let hover = ctx.state.try_lock().ok().and_then(|s| s.hovered_idx).is_some();
                if let Ok(hc) = LoadCursorW(None, if hover { IDC_HAND } else { IDC_ARROW }) {
                    let _ = SetCursor(hc);
                    return LRESULT(1);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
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
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let mut st = ctx.state.lock().unwrap();
            match st.editing {
                EditingField::Name => {
                    if vk == VK_ESCAPE.0 || vk == VK_RETURN.0 {
                        st.editing = EditingField::None;
                        let _ = storage::save_settings(&st.settings);
                    } else if vk == VK_BACK.0 {
                        st.settings.display_name.pop();
                        let _ = storage::save_settings(&st.settings);
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::Task => {
                    if vk == VK_ESCAPE.0 {
                        st.editing = EditingField::None;
                    } else if vk == VK_RETURN.0 {
                        apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddTask, 0.0, D2D_RECT_F::default());
                    } else if vk == VK_BACK.0 {
                        st.task_draft.pop();
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::Reminder => {
                    if vk == VK_ESCAPE.0 {
                        st.editing = EditingField::None;
                    } else if vk == VK_RETURN.0 {
                        apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddReminder, 0.0, D2D_RECT_F::default());
                    } else if vk == VK_BACK.0 {
                        st.rem_draft.pop();
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::QuickNote => {
                    if vk == VK_ESCAPE.0 {
                        st.editing = EditingField::None;
                    } else if vk == VK_RETURN.0 {
                        apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddQuickNote, 0.0, D2D_RECT_F::default());
                    } else if vk == VK_BACK.0 {
                        st.note_draft.pop();
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::CalendarUrl => {
                    if vk == VK_ESCAPE.0 {
                        st.editing = EditingField::None;
                    } else if vk == VK_RETURN.0 {
                        apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::SyncCalendarIcs, 0.0, D2D_RECT_F::default());
                    } else if vk == VK_BACK.0 {
                        st.ics_draft.pop();
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::GithubUser => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::SaveFeedHandles, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.github_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::WeatherCity => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::SaveFeedHandles, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.weather_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::SecretToken => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::SaveSelectedToken, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.token_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::FinBudget => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::SaveFinanceBudget, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.fin_budget_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::FinAmount => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { st.editing = EditingField::FinCategory; }
                    else if vk == VK_BACK.0 { st.fin_amount_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::FinCategory => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddControlFinanceEntry, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.fin_cat_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::CalTitle => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddControlCalEvent, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.cal_title_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::CalTime => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddControlCalEvent, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.cal_time_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::SiteName => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { st.editing = EditingField::SiteUrl; }
                    else if vk == VK_BACK.0 { st.site_name_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::SiteUrl => {
                    if vk == VK_ESCAPE.0 { st.editing = EditingField::None; }
                    else if vk == VK_RETURN.0 { apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, Action::AddControlSite, 0.0, D2D_RECT_F::default()); }
                    else if vk == VK_BACK.0 { st.site_url_draft.pop(); }
                    let _ = InvalidateRect(hwnd, None, false);
                }
                EditingField::None => {}
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32) {
                if !c.is_control() {
                    let mut st = ctx.state.lock().unwrap();
                    match st.editing {
                        EditingField::Name if st.settings.display_name.len() < 26 => {
                            st.settings.display_name.push(c);
                            let _ = storage::save_settings(&st.settings);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::Task if st.task_draft.len() < 64 => {
                            st.task_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::Reminder if st.rem_draft.len() < 96 => {
                            st.rem_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::QuickNote if st.note_draft.len() < 120 => {
                            st.note_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::CalendarUrl if st.ics_draft.len() < 240 => {
                            st.ics_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::GithubUser if st.github_draft.len() < 64 => {
                            st.github_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::WeatherCity if st.weather_draft.len() < 64 => {
                            st.weather_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::SecretToken if st.token_draft.len() < 200 => {
                            st.token_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::FinBudget if (c.is_ascii_digit() || c == '.') && st.fin_budget_draft.len() < 12 => {
                            st.fin_budget_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::FinAmount if (c.is_ascii_digit() || c == '.') && st.fin_amount_draft.len() < 12 => {
                            st.fin_amount_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::FinCategory if st.fin_cat_draft.len() < 40 => {
                            st.fin_cat_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::CalTitle if st.cal_title_draft.len() < 64 => {
                            st.cal_title_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::CalTime if st.cal_time_draft.len() < 24 => {
                            st.cal_time_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::SiteName if st.site_name_draft.len() < 24 => {
                            st.site_name_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        EditingField::SiteUrl if st.site_url_draft.len() < 180 => {
                            st.site_url_draft.push(c);
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        _ => {}
                    }
                }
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
                    apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, hit.1, x, hit.0);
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
                let _ = storage::save_settings(&st.settings);
                st.last_data_mtime = std::fs::metadata(storage::data_path()).and_then(|m| m.modified()).ok();
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if let Some((rc, act)) = st
                .hits
                .iter()
                .find(|h| x >= h.rect.left && x <= h.rect.right && y >= h.rect.top && y <= h.rect.bottom)
                .map(|h| (h.rect, h.action))
            {
                apply_action(hwnd, &ctx.state, &mut ctx.ui, &mut st, act, x, rc);
                let _ = InvalidateRect(hwnd, None, false);
            } else if st.editing != EditingField::None {
                st.editing = EditingField::None;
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
            let cur_mtime = std::fs::metadata(storage::data_path())
                .and_then(|m| m.modified())
                .ok();
            let mut changed = st.overlay_online != online;
            st.overlay_online = online;
            if cur_mtime != st.last_data_mtime {
                st.last_data_mtime = cur_mtime;
                let d = storage::load_user_data();
                st.saved_counts = (d.clipboard_items.len(), d.shelf_items.len(), d.notes.len());
                st.user_data = d;
                changed = true;
            }
            if st.tab == NavTab::Overview || st.tab == NavTab::Tools {
                st.runtime = storage::load_runtime_telemetry();
                changed = true;
            }
            if changed {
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

    unsafe {
        let mutex_wide = wide(CONTROL_MUTEX_NAME);
        let mutex = windows::Win32::System::Threading::CreateMutexW(
            None,
            false,
            PCWSTR(mutex_wide.as_ptr()),
        )
        .ok();
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let cls = wide("LumoraIslandControlWindow");
            if let Ok(existing) = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) {
                if !existing.0.is_null() {
                    if IsIconic(existing).as_bool() {
                        let _ = ShowWindow(existing, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(existing, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(existing);
                }
            }
            return;
        }
        let _keep_ctrl_mutex = mutex;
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
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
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
        let backdrop_acrylic: u32 = 3; // DWMSBT_TRANSIENTWINDOW
        extend_dwm_glass_frame(hwnd);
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
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(38),
            (&backdrop_acrylic as *const u32).cast(),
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

        let user_data = storage::load_user_data();
        let initial_ics = user_data.settings.calendar_ics_url.clone();
        let initial_gh = user_data.settings.github_username.clone();
        let initial_wc = user_data.settings.weather_city.clone();
        let initial_bd = if user_data.finance.monthly_budget > 0.0 {
            format!("{:.0}", user_data.finance.monthly_budget)
        } else {
            String::new()
        };
        let runtime = storage::load_runtime_telemetry();
        let state = Arc::new(Mutex::new(ControlState {
            surface_mode: SurfaceMode::Notch,
            tab: NavTab::Overview,
            scroll_y: 0.0,
            max_scroll: 0.0,
            settings: user_data.settings.clone(),
            saved_counts: (
                user_data.clipboard_items.len(),
                user_data.shelf_items.len(),
                user_data.notes.len(),
            ),
            user_data,
            runtime,
            overlay_online: ipc::is_overlay_running(),
            portable: storage::is_portable_mode(),
            store_packaged: storage::is_store_packaged(),
            avatar_filter: 0,
            widget_cat_filter: 0,
            selected_secret_svc: 0,
            editing: EditingField::None,
            task_draft: String::new(),
            rem_draft: String::new(),
            note_draft: String::new(),
            ics_draft: initial_ics,
            ics_status: String::new(),
            github_draft: initial_gh,
            weather_draft: initial_wc,
            token_draft: String::new(),
            fin_budget_draft: initial_bd,
            fin_is_income: false,
            fin_amount_draft: String::new(),
            fin_cat_draft: String::new(),
            cal_title_draft: String::new(),
            cal_time_draft: String::new(),
            site_name_draft: String::new(),
            site_url_draft: String::new(),
            clear_include_pinned: false,
            update_status: String::new(),
            pending_update: None,
            last_data_mtime: std::fs::metadata(storage::data_path()).and_then(|m| m.modified()).ok(),
            hovered_idx: None,
            dragging_slider: None,
            hits: Vec::new(),
        }));

        let ctx = Box::new(AppCtx {
            state: Arc::clone(&state),
            ui,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);

        let _ = SetTimer(hwnd, 1, 1500, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        trim_control_working_set();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CoUninitialize();
    }
}
