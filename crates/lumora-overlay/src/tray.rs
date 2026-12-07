use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use lumora_core::{PRODUCT_NAME, PRODUCT_TAGLINE, ShapeStyle, THEME_PALETTES, storage};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
    GetCursorPos, HICON, LR_DEFAULTCOLOR, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu,
    WM_APP,
};

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 0x101;
pub const TRAY_ICON_ID: u32 = 1;

pub const CMD_OPEN_CONTROL: usize = 1001;
pub const CMD_TOGGLE_ENABLED: usize = 1002;
pub const CMD_SHAPE_NOTCH: usize = 1010;
pub const CMD_SHAPE_PILL: usize = 1011;
pub const CMD_SHAPE_WIN11: usize = 1012;
pub const CMD_SHAPE_LINE: usize = 1013;
pub const CMD_TIMER_5M: usize = 1020;
pub const CMD_TIMER_25M: usize = 1021;
pub const CMD_TIMER_STOP: usize = 1022;
pub const CMD_THEME_BASE: usize = 1100;
pub const CMD_EXIT: usize = 1999;

const ICON_PNG_32: &[u8] = include_bytes!("../../../assets/brand/lumora-icon-32.png");

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let hicon = unsafe {
            CreateIconFromResourceEx(
                ICON_PNG_32,
                true,
                0x0003_0000,
                32,
                32,
                LR_DEFAULTCOLOR,
            )
            .unwrap_or_default()
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: hicon,
            ..Default::default()
        };

        let tip_text = format!("{PRODUCT_NAME} - {PRODUCT_TAGLINE}");
        let tip: Vec<u16> = OsStr::new(&tip_text).encode_wide().collect();
        let copy_len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };

        Self { hwnd, hicon, added }
    }

    pub fn show_context_menu(&self) {
        let settings = storage::load_settings();
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let Ok(shape_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(menu);
                return;
            };
            let Ok(theme_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(shape_menu);
                let _ = DestroyMenu(menu);
                return;
            };
            let Ok(timer_menu) = CreatePopupMenu() else {
                let _ = DestroyMenu(theme_menu);
                let _ = DestroyMenu(shape_menu);
                let _ = DestroyMenu(menu);
                return;
            };

            let append_str = |hmenu, flags, id: usize, text: &str| {
                let wide: Vec<u16> = OsStr::new(text).encode_wide().chain(Some(0)).collect();
                let _ = AppendMenuW(hmenu, flags, id, PCWSTR(wide.as_ptr()));
            };

            append_str(menu, MF_STRING, CMD_OPEN_CONTROL, "Open Lumora Control Center");
            append_str(
                menu,
                MF_STRING,
                CMD_TOGGLE_ENABLED,
                if settings.enabled {
                    "Hide Island"
                } else {
                    "Show Island"
                },
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            append_str(
                shape_menu,
                if settings.shape_style == ShapeStyle::Notch {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                },
                CMD_SHAPE_NOTCH,
                "Top-Edge Notch",
            );
            append_str(
                shape_menu,
                if settings.shape_style == ShapeStyle::Pill {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                },
                CMD_SHAPE_PILL,
                "Floating Pill",
            );
            append_str(
                shape_menu,
                if settings.shape_style == ShapeStyle::Win11 {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                },
                CMD_SHAPE_WIN11,
                "Windows 11 Card",
            );
            append_str(
                shape_menu,
                if settings.shape_style == ShapeStyle::Line {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                },
                CMD_SHAPE_LINE,
                "Ultra-Slim Line",
            );
            append_str(menu, MF_POPUP, shape_menu.0 as usize, "Island Shape");

            for (idx, theme) in THEME_PALETTES.iter().enumerate() {
                let checked = settings.theme_preset.eq_ignore_ascii_case(theme.id);
                append_str(
                    theme_menu,
                    if checked {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    },
                    CMD_THEME_BASE + idx,
                    theme.name,
                );
            }
            append_str(menu, MF_POPUP, theme_menu.0 as usize, "Theme Palette");

            append_str(timer_menu, MF_STRING, CMD_TIMER_5M, "5 Minute Focus Timer");
            append_str(timer_menu, MF_STRING, CMD_TIMER_25M, "25 Minute Pomodoro");
            append_str(timer_menu, MF_STRING, CMD_TIMER_STOP, "Stop Active Timer");
            append_str(menu, MF_POPUP, timer_menu.0 as usize, "Quick Timer");

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_str(menu, MF_STRING, CMD_EXIT, "Exit Lumora Island");

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );

            let _ = DestroyMenu(timer_menu);
            let _ = DestroyMenu(theme_menu);
            let _ = DestroyMenu(shape_menu);
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: TRAY_ICON_ID,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

pub fn launch_control_center() {
    let exe_path = std::env::current_exe().ok();
    let dir = exe_path
        .as_ref()
        .and_then(|p| p.parent())
        .map(|d| d.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let candidates = [
        dir.join("lumora-control.exe"),
        dir.join("LumoraControl.exe"),
        dir.join("Lumora Island.exe"),
    ];
    for candidate in candidates {
        if candidate.exists() {
            let _ = std::process::Command::new(candidate).spawn();
            return;
        }
    }
}
