//! Lumora Desktop Suite tools: Screen OCR, 11x11 Color Picker (HEX/RGB/HSL/OKLCH), Voice Memo WAV,
//! Beam-to-Phone Wi-Fi QR HTTP server, Quick Look preview, Screenshot capture, Window Tiling,
//! Saved Window Layouts, Coffee Keep-Awake, and Conferencing Mic Mute.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{
    NotificationHistoryItem, SavedWindowRect, WindowLayoutPreset, qr::{self, QrMatrix}, storage,
};
use windows::core::{Interface, PCWSTR};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1CreateFactory, ID2D1Bitmap,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt,
    CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, GetPixel, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromWindow, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LBUTTON, VK_LWIN, VK_MENU, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetCursorPos,
    GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IDC_ARROW, IDC_CROSS, IsIconic, IsWindowVisible, LoadCursorW, MSG,
    PM_REMOVE, PeekMessageW, RegisterClassExW, SM_CMONITORS, SM_CXSCREEN, SM_CYSCREEN, SW_MAXIMIZE,
    SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::glass::{d2d, draw_liquid_glass_panel};

unsafe extern "system" fn simple_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

static PICKER_ACTIVE: AtomicBool = AtomicBool::new(false);
static VOICE_RECORDING: AtomicBool = AtomicBool::new(false);
static QR_STUDIO_ACTIVE: AtomicBool = AtomicBool::new(false);
static VOICE_OUT_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static BEAM_CACHE: Mutex<Option<(String, String, QrMatrix, Instant)>> = Mutex::new(None);

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(
        lpsz_command: *const u16,
        lpsz_return_string: *mut u16,
        cch_return: u32,
        hwnd_callback: *mut std::ffi::c_void,
    ) -> u32;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn copy_text_to_clipboard(text: &str) {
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

pub fn push_lumora_toast(title: &str, body: &str) {
    let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let _ = storage::add_notification(NotificationHistoryItem {
        id: now_u.saturating_mul(1000).saturating_add((now_u % 997) + 1),
        app_name: "Lumora Island".to_string(),
        title: title.to_string(),
        body: body.to_string(),
        time_label: "Now".to_string(),
        timestamp_unix: now_u,
    });
}

/// Applies or releases Coffee Keep-Awake execution state cleanly.
pub fn apply_keep_awake(enabled: bool) {
    unsafe {
        if enabled {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        } else {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

/// Toggles hardware microphone mute on the default Communications capture device. Returns new muted state.
pub fn toggle_mic_mute() -> Option<bool> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<bool> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eCapture, eCommunications)?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let cur = ep.GetMute()?.as_bool();
            let next = !cur;
            ep.SetMute(next, std::ptr::null())?;
            Ok(next)
        })();
        CoUninitialize();
        res.ok()
    }
}

pub fn is_mic_muted() -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<bool> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eCapture, eCommunications)?;
            let ep: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            Ok(ep.GetMute()?.as_bool())
        })();
        CoUninitialize();
        res.unwrap_or(false)
    }
}

pub fn is_voice_recording() -> bool {
    VOICE_RECORDING.load(Ordering::Relaxed)
}

/// Toggles WAV voice memo recording saved under Documents\Lumora Memos.
pub fn toggle_voice_memo() {
    let was = VOICE_RECORDING.load(Ordering::SeqCst);
    if !was {
        let dir = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string()))
            .join("Documents")
            .join("Lumora Memos");
        let _ = std::fs::create_dir_all(&dir);
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let file_path = dir.join(format!("Memo_{ts}.wav"));
        *VOICE_OUT_PATH.lock().unwrap() = Some(file_path);
        unsafe {
            let _ = mciSendStringW(wide("close lumora_rec").as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut());
            let r1 = mciSendStringW(
                wide("open new type waveaudio alias lumora_rec").as_ptr(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
            );
            let r2 = mciSendStringW(
                wide("record lumora_rec").as_ptr(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
            );
            if r1 == 0 && r2 == 0 {
                VOICE_RECORDING.store(true, Ordering::SeqCst);
                push_lumora_toast("Voice Memo Recording", "Press Ctrl+Alt+M again to save WAV.");
            } else {
                push_lumora_toast("Voice Memo", "No microphone input device ready.");
            }
        }
    } else {
        VOICE_RECORDING.store(false, Ordering::SeqCst);
        let path_opt = VOICE_OUT_PATH.lock().unwrap().take();
        unsafe {
            let _ = mciSendStringW(wide("stop lumora_rec").as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut());
            if let Some(ref path) = path_opt {
                let cmd = format!("save lumora_rec \"{}\"", path.display());
                let _ = mciSendStringW(wide(&cmd).as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut());
                push_lumora_toast(
                    "Voice Memo Saved",
                    &path.file_name().and_then(|n| n.to_str()).unwrap_or("Memo.wav").to_string(),
                );
            }
            let _ = mciSendStringW(wide("close lumora_rec").as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut());
        }
    }
}

/// Captures full screen or launches area snip (`mode`: 3=Fullscreen, 4=Area Snip, 5=Snip Toolbar).
pub fn capture_screenshot(mode: u8) {
    if mode == 4 || mode == 5 {
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-screenclip:")
            .creation_flags(0x0800_0000)
            .spawn();
        return;
    }
    std::thread::spawn(|| {
        let dir = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string()))
            .join("Pictures")
            .join("Lumora Captures");
        let _ = std::fs::create_dir_all(&dir);
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let out_path = dir.join(format!("Lumora_{ts}.png"));
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        if save_screen_rect_png(0, 0, w, h, &out_path).is_ok() {
            copy_text_to_clipboard(&out_path.to_string_lossy());
            push_lumora_toast("Screenshot Saved", &out_path.to_string_lossy());
        }
    });
}

fn save_screen_rect_png(x: i32, y: i32, w: i32, h: i32, out_path: &Path) -> Result<(), String> {
    let px = grab_screen_bgra(x, y, w, h)?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> Result<(), String> {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("{e:?}"))?;
            let stream = wic.CreateStream().map_err(|e| format!("{e:?}"))?;
            let out_w = wide(&out_path.to_string_lossy());
            stream
                .InitializeFromFilename(PCWSTR(out_w.as_ptr()), 0x4000_0000) // GENERIC_WRITE
                .map_err(|e| format!("{e:?}"))?;
            let png_guid = windows::Win32::Graphics::Imaging::GUID_ContainerFormatPng;
            let encoder = wic
                .CreateEncoder(&png_guid, std::ptr::null())
                .map_err(|e| format!("{e:?}"))?;
            encoder.Initialize(&stream, windows::Win32::Graphics::Imaging::WICBitmapEncoderNoCache)
                .map_err(|e| format!("{e:?}"))?;
            let mut frame = None;
            encoder
                .CreateNewFrame(&mut frame, std::ptr::null_mut())
                .map_err(|e| format!("{e:?}"))?;
            let frame = frame.ok_or("No WIC frame")?;
            frame.Initialize(None).map_err(|e| format!("{e:?}"))?;
            frame.SetSize(w as u32, h as u32).map_err(|e| format!("{e:?}"))?;
            let mut fmt = GUID_WICPixelFormat32bppPBGRA;
            frame.SetPixelFormat(&mut fmt).map_err(|e| format!("{e:?}"))?;
            frame
                .WritePixels(h as u32, (w * 4) as u32, &px)
                .map_err(|e| format!("{e:?}"))?;
            frame.Commit().map_err(|e| format!("{e:?}"))?;
            encoder.Commit().map_err(|e| format!("{e:?}"))?;
            Ok(())
        })();
        CoUninitialize();
        res
    }
}

fn grab_screen_bgra(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
    if w <= 0 || h <= 0 {
        return Err("Empty rect".to_string());
    }
    unsafe {
        let scr_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(scr_dc);
        let bmp = CreateCompatibleBitmap(scr_dc, w, h);
        let old = SelectObject(mem_dc, bmp);
        let _ = BitBlt(mem_dc, 0, 0, w, h, scr_dc, x, y, SRCCOPY);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let rows = GetDIBits(mem_dc, bmp, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, scr_dc);
        if rows == 0 {
            return Err("GetDIBits failed".to_string());
        }
        // Force opaque alpha for OCR / PNG consistency
        for ch in buf.chunks_exact_mut(4) {
            ch[3] = 255;
        }
        Ok(buf)
    }
}

/// Starts local Wi-Fi Beam HTTP server for a file and returns (url, QrMatrix).
pub fn get_or_start_beam_qr(file_path: &Path) -> Option<(String, QrMatrix)> {
    let key = file_path.to_string_lossy().to_string();
    {
        let g = BEAM_CACHE.lock().unwrap();
        if let Some((ref cached_path, ref url, ref mat, started)) = *g {
            if cached_path == &key && started.elapsed() < Duration::from_secs(540) {
                return Some((url.clone(), QrMatrix { size: mat.size, modules: mat.modules.clone() }));
            }
        }
    }
    if !file_path.exists() {
        return None;
    }
    let ip = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let listener = TcpListener::bind("0.0.0.0:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let fname = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("lumora-file.bin")
        .to_string();
    let url = format!("http://{ip}:{port}/");
    let mat = qr::encode_qr(&url);
    let cloned_mat = QrMatrix { size: mat.size, modules: mat.modules.clone() };
    *BEAM_CACHE.lock().unwrap() = Some((key, url.clone(), mat, Instant::now()));

    let serve_path = file_path.to_path_buf();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        let deadline = Instant::now() + Duration::from_secs(600);
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let p = serve_path.clone();
                    let name = fname.clone();
                    std::thread::spawn(move || {
                        let mut req = [0u8; 512];
                        let _ = stream.read(&mut req);
                        if let Ok(data) = std::fs::read(&p) {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                data.len()
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(&data);
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(80)),
            }
        }
    });
    Some((url, cloned_mat))
}

fn send_key_combo(keys: &[VIRTUAL_KEY]) {
    let mut inputs = Vec::new();
    for &k in keys {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: k, ..Default::default() },
            },
        });
    }
    for &k in keys.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: k,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        });
    }
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TileCommand {
    LeftHalf,
    RightHalf,
    FillScreen,
    RestoreWindow,
    MissionControl,
    AppWindows,
    ArrangeGrid,
}

pub fn tile_foreground_window(cmd: TileCommand) {
    match cmd {
        TileCommand::MissionControl => {
            send_key_combo(&[VK_LWIN, VK_TAB]);
            return;
        }
        TileCommand::AppWindows => {
            send_key_combo(&[VK_CONTROL, VK_MENU, VK_TAB]);
            return;
        }
        TileCommand::ArrangeGrid => {
            arrange_top_windows_grid();
            return;
        }
        _ => {}
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return;
        }
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return;
        }
        let wa = mi.rcWork;
        let ww = wa.right - wa.left;
        let wh = wa.bottom - wa.top;
        match cmd {
            TileCommand::LeftHalf => {
                let _ = ShowWindow(fg, SW_RESTORE);
                let _ = SetWindowPos(fg, None, wa.left, wa.top, ww / 2, wh, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            TileCommand::RightHalf => {
                let _ = ShowWindow(fg, SW_RESTORE);
                let _ = SetWindowPos(fg, None, wa.left + ww / 2, wa.top, ww - ww / 2, wh, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            TileCommand::FillScreen => {
                let _ = ShowWindow(fg, SW_MAXIMIZE);
            }
            TileCommand::RestoreWindow => {
                let _ = ShowWindow(fg, SW_RESTORE);
            }
            _ => {}
        }
    }
}

fn enum_user_windows() -> Vec<(HWND, String, String, RECT)> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let vec = &mut *(lp.0 as *mut Vec<(HWND, String, String, RECT)>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);
        if title.contains("Lumora Island") || title == "Program Manager" {
            return BOOL(1);
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() || (rc.right - rc.left) < 180 || (rc.bottom - rc.top) < 120 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut exe = String::new();
        if pid != 0 {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut ebuf = [0u16; 512];
                let mut elen = ebuf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(ebuf.as_mut_ptr()), &mut elen).is_ok() {
                    exe = String::from_utf16_lossy(&ebuf[..elen as usize]);
                }
            }
        }
        vec.push((hwnd, title, exe, rc));
        BOOL(1)
    }
    let mut list = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

fn arrange_top_windows_grid() {
    let wins = enum_user_windows();
    let count = wins.len().min(4);
    if count == 0 {
        return;
    }
    unsafe {
        let wa_w = GetSystemMetrics(SM_CXSCREEN);
        let wa_h = GetSystemMetrics(SM_CYSCREEN) - 56;
        let cols = if count == 1 { 1 } else { 2 };
        let rows = if count <= 2 { 1 } else { 2 };
        let cw = wa_w / cols as i32;
        let ch = wa_h / rows as i32;
        for (i, (hwnd, _, _, _)) in wins.into_iter().take(count).enumerate() {
            let r = i / cols;
            let c = i % cols;
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetWindowPos(hwnd, None, c as i32 * cw, r as i32 * ch, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

pub fn capture_current_window_layout(name: &str) -> WindowLayoutPreset {
    let wins = enum_user_windows();
    let rects: Vec<SavedWindowRect> = wins
        .into_iter()
        .take(12)
        .map(|(_, title, exe, rc)| SavedWindowRect {
            title,
            exe,
            x: rc.left,
            y: rc.top,
            w: rc.right - rc.left,
            h: rc.bottom - rc.top,
        })
        .collect();
    let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let preset = WindowLayoutPreset {
        id: now_u,
        name: name.to_string(),
        monitor_count: unsafe { GetSystemMetrics(SM_CMONITORS).max(1) as u32 },
        windows: rects,
        launch_missing_apps: true,
        saved_label: "Saved".to_string(),
    };
    let _ = storage::save_window_layout_preset(preset.clone());
    preset
}

pub fn restore_window_layout(preset: &WindowLayoutPreset) {
    let open = enum_user_windows();
    let mut matched = HashMap::<usize, bool>::new();
    for (idx, saved) in preset.windows.iter().enumerate() {
        let exe_name = Path::new(&saved.exe).file_name().and_then(|s| s.to_str()).unwrap_or("");
        for (hwnd, title, live_exe, _) in &open {
            let live_name = Path::new(live_exe).file_name().and_then(|s| s.to_str()).unwrap_or("");
            if (!exe_name.is_empty() && live_name.eq_ignore_ascii_case(exe_name))
                || (!saved.title.is_empty() && title == &saved.title)
            {
                unsafe {
                    let _ = ShowWindow(*hwnd, SW_RESTORE);
                    let _ = SetWindowPos(*hwnd, None, saved.x, saved.y, saved.w, saved.h, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                matched.insert(idx, true);
                break;
            }
        }
        if !matched.contains_key(&idx) && preset.launch_missing_apps && !saved.exe.is_empty() {
            let _ = std::process::Command::new(&saved.exe).spawn();
        }
    }
}

/// Converts sRGB u8 to (HEX, RGB, HSL, OKLCH) strings for Color Picker loupe.
pub fn format_color_spaces(r: u8, g: u8, b: u8) -> (String, String, String, String) {
    let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
    let rgb = format!("rgb({r}, {g}, {b})");
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    let s = if d == 0.0 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };
    let h = if d == 0.0 {
        0.0
    } else if (max - rf).abs() < 1e-9 {
        60.0 * (((gf - bf) / d) % 6.0)
    } else if (max - gf).abs() < 1e-9 {
        60.0 * (((bf - rf) / d) + 2.0)
    } else {
        60.0 * (((rf - gf) / d) + 4.0)
    };
    let h_deg = if h < 0.0 { h + 360.0 } else { h };
    let hsl = format!("hsl({:.0}, {:.0}%, {:.0}%)", h_deg, s * 100.0, l * 100.0);

    // Linearize sRGB -> OKLab -> OKLCH
    let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let rl = lin(rf);
    let gl = lin(gf);
    let bl = lin(bf);
    let l_ = (0.4122214708 * rl + 0.5363325363 * gl + 0.0514459929 * bl).cbrt();
    let m_ = (0.2119034982 * rl + 0.6806995451 * gl + 0.1073969566 * bl).cbrt();
    let s_ = (0.0883024619 * rl + 0.2817188376 * gl + 0.6299787005 * bl).cbrt();
    let ok_l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let ok_a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let ok_b = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;
    let ok_c = (ok_a * ok_a + ok_b * ok_b).sqrt();
    let mut ok_h = ok_b.atan2(ok_a).to_degrees();
    if ok_h < 0.0 {
        ok_h += 360.0;
    }
    let oklch = format!("oklch({:.2} {:.3} {:.0})", ok_l, ok_c, ok_h);
    (hex, rgb, hsl, oklch)
}

/// Interactive 11x11 magnifying Color Picker loupe (`Ctrl+Alt+P`). Click to copy HEX.
pub fn toggle_color_picker() {
    if PICKER_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        run_color_picker_window();
        PICKER_ACTIVE.store(false, Ordering::SeqCst);
    });
}

fn run_color_picker_window() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = wide("LumoraColorPickerWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(simple_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let w = 228i32;
        let h = 236i32;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            100,
            100,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            CoUninitialize();
            return;
        }
        let d2d_fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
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
        let rt_dc: ID2D1DCRenderTarget = d2d_fac.CreateDCRenderTarget(&props).unwrap();
        let rt: ID2D1RenderTarget = rt_dc.cast().unwrap();
        let mem_dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO {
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
        let dib = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        let _ = SelectObject(mem_dc, dib);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let settings = storage::load_settings();
        let cols = settings.resolved_colors();
        let mut prev_lbutton = false;

        loop {
            if (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 {
                break;
            }
            let ldown = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
            let mut cur = POINT::default();
            let _ = GetCursorPos(&mut cur);
            let scr_dc = GetDC(None);
            let mut grid = [(0u8, 0u8, 0u8); 121];
            for dy in -5..=5 {
                for dx in -5..=5 {
                    let cref = GetPixel(scr_dc, cur.x + dx, cur.y + dy).0;
                    let r = (cref & 0xFF) as u8;
                    let g = ((cref >> 8) & 0xFF) as u8;
                    let b = ((cref >> 16) & 0xFF) as u8;
                    grid[((dy + 5) * 11 + (dx + 5)) as usize] = (r, g, b);
                }
            }
            let _ = ReleaseDC(None, scr_dc);
            let (cr, cg, cb) = grid[60];
            let (hex, rgb, hsl, oklch) = format_color_spaces(cr, cg, cb);

            if !ldown && prev_lbutton {
                copy_text_to_clipboard(&hex);
                push_lumora_toast("Color Copied", &format!("{hex}  |  {oklch}"));
                break;
            }
            prev_lbutton = ldown;

            let _ = rt_dc.BindDC(mem_dc, &RECT { left: 0, top: 0, right: w, bottom: h });
            rt.BeginDraw();
            rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            let panel = D2D_RECT_F { left: 2.0, top: 2.0, right: w as f32 - 2.0, bottom: h as f32 - 2.0 };
            draw_liquid_glass_panel(&rt, panel, 16.0, cols.bg, cols.accent, cols.border, 0.94, settings.glass_refraction);

            // 11x11 pixel grid
            let gx0 = 18.0;
            let gy0 = 14.0;
            let cell = 17.4f32;
            for r_i in 0..11 {
                for c_i in 0..11 {
                    let (pr, pg, pb) = grid[r_i * 11 + c_i];
                    if let Ok(br) = rt.CreateSolidColorBrush(
                        &D2D1_COLOR_F { r: pr as f32 / 255.0, g: pg as f32 / 255.0, b: pb as f32 / 255.0, a: 1.0 },
                        None,
                    ) {
                        let rc = D2D_RECT_F {
                            left: gx0 + c_i as f32 * cell,
                            top: gy0 + r_i as f32 * cell * 0.72,
                            right: gx0 + (c_i + 1) as f32 * cell - 1.0,
                            bottom: gy0 + (r_i + 1) as f32 * cell * 0.72 - 1.0,
                        };
                        rt.FillRectangle(&rc, &br);
                    }
                }
            }
            // Center reticle + readouts
            if let Ok(rim) = rt.CreateSolidColorBrush(&d2d(cols.accent, 0.95), None) {
                rt.DrawRectangle(
                    &D2D_RECT_F {
                        left: gx0 + 5.0 * cell - 1.0,
                        top: gy0 + 5.0 * cell * 0.72 - 1.0,
                        right: gx0 + 6.0 * cell,
                        bottom: gy0 + 6.0 * cell * 0.72,
                    },
                    &rim,
                    1.6,
                    None,
                );
            }
            let fmt_res: windows::core::Result<IDWriteTextFormat> = dw.CreateTextFormat(
                PCWSTR(wide("Consolas").as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                PCWSTR(wide("en-us").as_ptr()),
            );
            if let (Ok(fmt), Ok(br_fg), Ok(br_sec)) = (
                fmt_res,
                rt.CreateSolidColorBrush(&d2d(cols.fg, 1.0), None),
                rt.CreateSolidColorBrush(&d2d(cols.secondary, 0.95), None),
            ) {
                let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let w_hex = wide(&format!("{hex}  (Click to copy)"));
                rt.DrawText(&w_hex, &fmt, &D2D_RECT_F { left: 16.0, top: 158.0, right: w as f32 - 12.0, bottom: 176.0 }, &br_fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                let w_rgb = wide(&format!("{rgb}\n{hsl}\n{oklch}"));
                rt.DrawText(&w_rgb, &fmt, &D2D_RECT_F { left: 16.0, top: 178.0, right: w as f32 - 12.0, bottom: 226.0 }, &br_sec, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
            let _ = rt.EndDraw(None, None);

            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let px = if cur.x + w + 22 > sw { cur.x - w - 18 } else { cur.x + 18 };
            let py = if cur.y + h + 22 > sh { cur.y - h - 18 } else { cur.y + 18 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&POINT { x: px, y: py }),
                Some(&SIZE { cx: w, cy: h }),
                mem_dc,
                Some(&POINT { x: 0, y: 0 }),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            std::thread::sleep(Duration::from_millis(24));
        }

        let _ = DestroyWindow(hwnd);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
        CoUninitialize();
    }
}

/// Runs native Windows.Media.Ocr across the foreground screen area or full monitor (`Ctrl+Alt+T`).
pub fn run_screen_ocr() {
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let rc = {
            let fg = GetForegroundWindow();
            let mut r = RECT::default();
            if !fg.0.is_null() && GetWindowRect(fg, &mut r).is_ok() && (r.right - r.left) > 80 {
                r
            } else {
                RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
            }
        };
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        let Ok(bgra) = grab_screen_bgra(rc.left, rc.top, w, h) else {
            CoUninitialize();
            return;
        };
        let res_txt = (|| -> windows::core::Result<String> {
            let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
            let writer = DataWriter::new()?;
            writer.WriteBytes(&bgra)?;
            let buf = writer.DetachBuffer()?;
            let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&buf, BitmapPixelFormat::Bgra8, w, h, BitmapAlphaMode::Premultiplied)?;
            let ocr_res = engine.RecognizeAsync(&bmp)?.get()?;
            let mut out = String::new();
            let lines = ocr_res.Lines()?;
            for i in 0..lines.Size()? {
                let line = lines.GetAt(i)?;
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&line.Text()?.to_string_lossy());
            }
            Ok(out)
        })();
        match res_txt {
            Ok(txt) if !txt.trim().is_empty() => {
                copy_text_to_clipboard(txt.trim());
                let lines = txt.lines().count();
                push_lumora_toast("Screen OCR Copied", &format!("Extracted {lines} line(s) from active screen."));
            }
            _ => push_lumora_toast("Screen OCR", "No readable text found in the active window."),
        }
        CoUninitialize();
    });
}

/// Evaluates basic arithmetic and unit conversions (`5 km to mi`, `20% of 150`, `1450 * 0.18`).
pub fn eval_math_or_units(raw: &str) -> Option<String> {
    let q = raw.trim().trim_start_matches('=').trim();
    if q.is_empty() {
        return None;
    }
    let low = q.to_ascii_lowercase();
    if let Some((num_s, unit_part)) = low.split_once(" to ") {
        if let Some((val_s, from_u)) = num_s.trim().rsplit_once(' ') {
            if let Ok(v) = val_s.trim().parse::<f64>() {
                let to_u = unit_part.trim();
                let res = match (from_u.trim(), to_u) {
                    ("km", "mi") | ("km", "miles") => Some((v * 0.621371, "mi")),
                    ("mi", "km") | ("miles", "km") => Some((v * 1.60934, "km")),
                    ("m", "ft") => Some((v * 3.28084, "ft")),
                    ("ft", "m") => Some((v / 3.28084, "m")),
                    ("kg", "lb") | ("kg", "lbs") => Some((v * 2.20462, "lb")),
                    ("lb", "kg") | ("lbs", "kg") => Some((v / 2.20462, "kg")),
                    ("c", "f") => Some((v * 9.0 / 5.0 + 32.0, "F")),
                    ("f", "c") => Some(((v - 32.0) * 5.0 / 9.0, "C")),
                    ("gb", "mb") => Some((v * 1024.0, "MB")),
                    ("mb", "gb") => Some((v / 1024.0, "GB")),
                    _ => None,
                };
                if let Some((ans, u)) = res {
                    return Some(format!("= {:.2} {u}", ans));
                }
            }
        }
    }
    if let Some((pct_s, rhs)) = low.split_once("% of ") {
        if let (Ok(p), Ok(val)) = (pct_s.trim().parse::<f64>(), rhs.trim().parse::<f64>()) {
            return Some(format!("= {:.2}", (p / 100.0) * val));
        }
    }
    let ops: &[(&str, char, fn(f64, f64) -> f64)] = &[
        ("+", '+', |a, b| a + b),
        ("-", '-', |a, b| a - b),
        ("*", '*', |a, b| a * b),
        ("/", '/', |a, b| if b != 0.0 { a / b } else { 0.0 }),
    ];
    for &(_, op, fn_op) in ops {
        if let Some((a, b)) = q.split_once(op) {
            if let (Ok(x), Ok(y)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
                return Some(format!("= {:.4}", fn_op(x, y)).trim_end_matches('0').trim_end_matches('.').to_string());
            }
        }
    }
    None
}

/// Spacebar Quick Look floating Liquid Glass preview for images, text/code, or file summaries.
pub fn open_quick_look(path: PathBuf) {
    if !path.exists() {
        return;
    }
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = wide("LumoraQuickLookWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(simple_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let w = 620i32;
        let h = 440i32;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(wide("Lumora Quick Look").as_ptr()),
            WS_POPUP,
            (sw - w) / 2,
            (sh - h) / 2,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            CoUninitialize();
            return;
        }
        let d2d_fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
        let rt_dc: ID2D1DCRenderTarget = d2d_fac
            .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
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

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut img_bmp: Option<ID2D1Bitmap> = None;
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif") {
            if let Ok(bytes) = std::fs::read(&path) {
                img_bmp = decode_image_to_d2d(&rt, &bytes);
            }
        }
        let text_preview = if img_bmp.is_none() {
            if path.is_dir() {
                let count = std::fs::read_dir(&path).map(|r| r.count()).unwrap_or(0);
                format!("Folder: {}\nContains {count} item(s).\n\nPress Esc or Spacebar to close Quick Look.", path.display())
            } else if matches!(ext.as_str(), "txt" | "md" | "rs" | "json" | "toml" | "py" | "js" | "ts" | "css" | "html" | "log" | "csv" | "xml") {
                std::fs::read_to_string(&path)
                    .map(|s| s.chars().take(1800).collect())
                    .unwrap_or_else(|_| "Unable to decode text file.".to_string())
            } else {
                let kb = std::fs::metadata(&path).map(|m| m.len() / 1024).unwrap_or(0);
                format!("File: {}\nSize: {kb} KB\nType: .{}", path.display(), ext)
            }
        } else {
            String::new()
        };

        let settings = storage::load_settings();
        let cols = settings.resolved_colors();
        let _ = rt_dc.BindDC(mem_dc, &RECT { left: 0, top: 0, right: w, bottom: h });
        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
        draw_liquid_glass_panel(
            &rt,
            D2D_RECT_F { left: 4.0, top: 4.0, right: w as f32 - 4.0, bottom: h as f32 - 4.0 },
            20.0,
            cols.bg,
            cols.accent,
            cols.border,
            0.96,
            settings.glass_refraction,
        );
        let title_str = format!("Quick Look  -  {}   (Esc / Space to close)", path.file_name().and_then(|n| n.to_str()).unwrap_or("File"));
        if let (Ok(fmt_h), Ok(br_fg)) = (
            dw.CreateTextFormat(PCWSTR(wide("Segoe UI Variable Display").as_ptr()), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL, 13.5, PCWSTR(wide("en-us").as_ptr())),
            rt.CreateSolidColorBrush(&d2d(cols.fg, 1.0), None),
        ) {
            let _ = fmt_h.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            rt.DrawText(&wide(&title_str), &fmt_h, &D2D_RECT_F { left: 20.0, top: 14.0, right: w as f32 - 20.0, bottom: 42.0 }, &br_fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
        if let Some(ref bmp) = img_bmp {
            rt.DrawBitmap(
                bmp,
                Some(&D2D_RECT_F { left: 24.0, top: 52.0, right: w as f32 - 24.0, bottom: h as f32 - 24.0 }),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        } else if let (Ok(fmt_b), Ok(br_sec)) = (
            dw.CreateTextFormat(PCWSTR(wide("Consolas").as_ptr()), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL, 11.5, PCWSTR(wide("en-us").as_ptr())),
            rt.CreateSolidColorBrush(&d2d(cols.secondary, 0.96), None),
        ) {
            let _ = fmt_b.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = fmt_b.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            rt.DrawText(&wide(&text_preview), &fmt_b, &D2D_RECT_F { left: 22.0, top: 54.0, right: w as f32 - 22.0, bottom: h as f32 - 22.0 }, &br_sec, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
        let _ = rt.EndDraw(None, None);

        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&POINT { x: (sw - w) / 2, y: (sh - h) / 2 }),
            Some(&SIZE { cx: w, cy: h }),
            mem_dc,
            Some(&POINT { x: 0, y: 0 }),
            windows::Win32::Foundation::COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let opened = Instant::now();
        loop {
            if opened.elapsed() > Duration::from_millis(350) {
                let esc = (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0;
                let spc = (GetAsyncKeyState(VK_SPACE.0 as i32) as u16 & 0x8000) != 0;
                if esc || spc {
                    break;
                }
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = DestroyWindow(hwnd);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
        CoUninitialize();
    });
}

/// Interactive QR Code Studio (`Ctrl+Alt+Q`): renders Clipboard or custom URL/text with Square / Rounded dots + SVG save.
pub fn toggle_qr_studio() {
    if QR_STUDIO_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let user_d = storage::load_user_data();
        let seed_text = user_d
            .clipboard_items
            .first()
            .map(|c| c.text.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "https://lumora-island.app".to_string());
        run_qr_studio_window(seed_text);
        QR_STUDIO_ACTIVE.store(false, Ordering::SeqCst);
    });
}

fn run_qr_studio_window(seed_text: String) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = wide("LumoraQrStudioWindow");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(simple_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let w = 320i32;
        let h = 380i32;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(wide("Lumora QR Studio").as_ptr()),
            WS_POPUP,
            (sw - w) / 2,
            (sh - h) / 2,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            CoUninitialize();
            return;
        }
        let d2d_fac: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
        let rt_dc: ID2D1DCRenderTarget = d2d_fac
            .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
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

        let mat = qr::encode_qr(&seed_text);
        let settings = storage::load_settings();
        let cols = settings.resolved_colors();
        let _ = rt_dc.BindDC(mem_dc, &RECT { left: 0, top: 0, right: w, bottom: h });
        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
        draw_liquid_glass_panel(
            &rt,
            D2D_RECT_F { left: 4.0, top: 4.0, right: w as f32 - 4.0, bottom: h as f32 - 4.0 },
            20.0,
            cols.bg,
            cols.accent,
            cols.border,
            0.96,
            settings.glass_refraction,
        );
        if let (Ok(fmt_h), Ok(br_fg), Ok(br_sec)) = (
            dw.CreateTextFormat(PCWSTR(wide("Segoe UI Variable Display").as_ptr()), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL, 13.0, PCWSTR(wide("en-us").as_ptr())),
            rt.CreateSolidColorBrush(&d2d(cols.fg, 1.0), None),
            rt.CreateSolidColorBrush(&d2d(cols.secondary, 0.9), None),
        ) {
            let _ = fmt_h.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = fmt_h.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            rt.DrawText(&wide("Lumora QR Code Studio"), &fmt_h, &D2D_RECT_F { left: 16.0, top: 14.0, right: w as f32 - 16.0, bottom: 40.0 }, &br_fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            let clip_disp: String = seed_text.chars().take(40).collect();
            rt.DrawText(&wide(&format!("{clip_disp}\nPress C to Save SVG  |  Esc to close")), &fmt_h, &D2D_RECT_F { left: 16.0, top: 312.0, right: w as f32 - 16.0, bottom: 364.0 }, &br_sec, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
        crate::glass::draw_qr_matrix(&rt, D2D_RECT_F { left: 36.0, top: 52.0, right: 284.0, bottom: 300.0 }, &mat, true);
        let _ = rt.EndDraw(None, None);

        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&POINT { x: (sw - w) / 2, y: (sh - h) / 2 }),
            Some(&SIZE { cx: w, cy: h }),
            mem_dc,
            Some(&POINT { x: 0, y: 0 }),
            windows::Win32::Foundation::COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let opened = Instant::now();
        loop {
            if (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 {
                break;
            }
            if opened.elapsed() > Duration::from_millis(300) && (GetAsyncKeyState(0x43) as u16 & 0x8000) != 0 {
                let dir = storage::shelf_dir();
                let _ = std::fs::create_dir_all(&dir);
                let svg_path = dir.join("lumora_qr.svg");
                let _ = std::fs::write(&svg_path, mat.to_svg(true));
                copy_text_to_clipboard(&svg_path.to_string_lossy());
                push_lumora_toast("QR Saved as SVG", &svg_path.to_string_lossy());
                break;
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = DestroyWindow(hwnd);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
        CoUninitialize();
    }
}

fn decode_image_to_d2d(rt: &ID2D1RenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let dec = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        let stride = w * 4;
        let mut px = vec![0u8; (stride * h) as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut px).ok()?;
        rt.CreateBitmap(
            D2D_SIZE_U { width: w, height: h },
            Some(px.as_ptr().cast()),
            stride,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            },
        )
        .ok()
    }
}
