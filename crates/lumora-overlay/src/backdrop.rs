use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;

use lumora_core::{BackdropMaterial, RgbaColor};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, HRGN, SetWindowRgn};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_TOPMOST, HTTRANSPARENT, MA_NOACTIVATE, RegisterClassExW,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};

#[repr(C)]
struct AccentPolicy {
    accent_state: i32,
    accent_flags: i32,
    gradient_color: u32,
    animation_id: i32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: i32,
    data: *mut std::ffi::c_void,
    size: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

fn get_set_wca() -> Option<SetWindowCompositionAttributeFn> {
    static FN_PTR: OnceLock<Option<usize>> = OnceLock::new();
    let ptr = *FN_PTR.get_or_init(|| unsafe {
        let user32: Vec<u16> = OsStr::new("user32.dll")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let hmod = GetModuleHandleW(PCWSTR(user32.as_ptr())).ok()?;
        let proc = GetProcAddress(hmod, windows::core::s!("SetWindowCompositionAttribute"))?;
        Some(proc as usize)
    });
    ptr.map(|addr| unsafe { std::mem::transmute(addr) })
}

unsafe extern "system" fn backdrop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct DwmBackdrop {
    hwnd: HWND,
    visible: bool,
    last_rect: (i32, i32, i32, i32, i32),
    last_state: (i32, u32),
}

impl DwmBackdrop {
    pub fn create() -> Self {
        let class_name: Vec<u16> = OsStr::new("LumoraIslandBackdrop")
            .encode_wide()
            .chain(Some(0))
            .collect();

        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(backdrop_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                PCWSTR(class_name.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                hinst,
                None,
            )
            .unwrap_or_default();

            Self {
                hwnd,
                visible: false,
                last_rect: (0, 0, 0, 0, -1),
                last_state: (-1, 0),
            }
        }
    }

    pub fn sync(
        &mut self,
        island_hwnd: HWND,
        material: BackdropMaterial,
        bg_color: RgbaColor,
        tint_alpha: f32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        corner_radius: i32,
        is_notch: bool,
        topmost: bool,
        should_show: bool,
    ) {
        if self.hwnd.0.is_null() {
            return;
        }
        let Some(set_wca) = get_set_wca() else {
            return;
        };

        if !should_show || material == BackdropMaterial::None || w <= 4 || h <= 4 {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
            return;
        }

        let accent_state = match material {
            BackdropMaterial::Blur => ACCENT_ENABLE_BLURBEHIND,
            BackdropMaterial::Acrylic | BackdropMaterial::LiquidGlass => ACCENT_ENABLE_ACRYLICBLURBEHIND,
            BackdropMaterial::None => ACCENT_DISABLED,
        };
        let abgr = bg_color.to_abgr_u32(Some(tint_alpha.clamp(0.08, 0.92)));

        if self.last_state != (accent_state, abgr) {
            let mut policy = AccentPolicy {
                accent_state,
                accent_flags: 0x10,
                gradient_color: abgr,
                animation_id: 0,
            };
            let mut data = WindowCompositionAttribData {
                attrib: WCA_ACCENT_POLICY,
                data: (&mut policy as *mut AccentPolicy).cast(),
                size: std::mem::size_of::<AccentPolicy>(),
            };
            unsafe {
                let _ = set_wca(self.hwnd, &mut data);
            }
            self.last_state = (accent_state, abgr);
        }

        let radius = corner_radius.max(2);
        if self.last_rect != (x, y, w, h, radius) {
            unsafe {
                let top_lift = if is_notch { radius } else { 0 };
                let rgn: HRGN = CreateRoundRectRgn(
                    1,
                    if is_notch { -top_lift } else { 1 },
                    w,
                    h,
                    radius * 2,
                    radius * 2,
                );
                let _ = SetWindowRgn(self.hwnd, rgn, false);
                let insert_after = if topmost { HWND_TOPMOST } else { island_hwnd };
                let _ = SetWindowPos(
                    self.hwnd,
                    insert_after,
                    x,
                    y,
                    w,
                    h,
                    SWP_NOACTIVATE,
                );
                let _ = SetWindowPos(
                    island_hwnd,
                    if topmost { HWND_TOPMOST } else { HWND::default() },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if topmost { Default::default() } else { SWP_NOZORDER },
                );
            }
            self.last_rect = (x, y, w, h, radius);
        }

        if !self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
    }
}
