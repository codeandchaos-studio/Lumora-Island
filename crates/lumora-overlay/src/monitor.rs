use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, GWL_STYLE,
    IsIconic, IsWindowVisible, WS_VISIBLE,
};

#[derive(Debug, Clone, Copy)]
pub struct MonitorMetrics {
    pub hmonitor: HMONITOR,
    pub rect: RECT,
    pub work_rect: RECT,
    pub dpi_scale: f32,
}

unsafe extern "system" fn enum_monitors_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data.0 as *mut Vec<MonitorMetrics>);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmonitor, &mut mi).as_bool() {
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        list.push(MonitorMetrics {
            hmonitor,
            rect: mi.rcMonitor,
            work_rect: mi.rcWork,
            dpi_scale: (dpi_x as f32 / 96.0).clamp(1.0, 3.0),
        });
    }
    BOOL(1)
}

pub fn enumerate_monitors() -> Vec<MonitorMetrics> {
    let mut list = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut list as *mut Vec<MonitorMetrics> as isize),
        );
    }
    list
}

pub fn resolve_target_monitor(target_monitor: i32) -> MonitorMetrics {
    let monitors = enumerate_monitors();
    if monitors.is_empty() {
        return MonitorMetrics {
            hmonitor: HMONITOR::default(),
            rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            dpi_scale: 1.0,
        };
    }

    if target_monitor < 0 {
        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() {
                let hm = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
                if let Some(found) = monitors.iter().find(|m| m.hmonitor == hm) {
                    return *found;
                }
            }
        }
    } else if target_monitor > 0 {
        let idx = (target_monitor - 1) as usize;
        if let Some(found) = monitors.get(idx) {
            return *found;
        }
    }

    unsafe {
        let primary = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if let Some(found) = monitors.iter().find(|m| m.hmonitor == primary) {
            return *found;
        }
    }
    monitors[0]
}

pub fn is_fullscreen_active_on_monitor(overlay_hwnd: HWND, target_mon: HMONITOR) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == overlay_hwnd {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        if (style & WS_VISIBLE.0) == 0 {
            return false;
        }

        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut class_buf) as usize;
        let class_name = String::from_utf16_lossy(&class_buf[..len]);
        if matches!(
            class_name.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
        ) {
            return false;
        }

        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
        if fg_mon != target_mon {
            return false;
        }

        if let Ok(quns) = SHQueryUserNotificationState() {
            if quns == QUNS_RUNNING_D3D_FULL_SCREEN || quns == QUNS_PRESENTATION_MODE || quns == QUNS_BUSY {
                // Only count QUNS_BUSY if the foreground window also fills the monitor cleanly.
                if quns != QUNS_BUSY {
                    return true;
                }
            }
        }

        let mut fg_rect = RECT::default();
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetWindowRect(fg, &mut fg_rect).is_ok() && GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return fg_rect.left <= mi.rcMonitor.left + 6
                && fg_rect.top <= mi.rcMonitor.top + 6
                && fg_rect.right >= mi.rcMonitor.right - 6
                && fg_rect.bottom >= mi.rcMonitor.bottom - 6;
        }
    }
    false
}
