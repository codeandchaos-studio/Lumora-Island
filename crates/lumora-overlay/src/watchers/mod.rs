pub mod audio;
pub mod bluetooth;
pub mod calendar;
pub mod input;
pub mod media;
pub mod notifications;
pub mod system;

use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::DataExchange::AddClipboardFormatListener;

static STOP_FLAG: AtomicBool = AtomicBool::new(false);

pub fn should_stop() -> bool {
    STOP_FLAG.load(Ordering::Relaxed)
}

pub fn start_all_watchers(hwnd: HWND) {
    STOP_FLAG.store(false, Ordering::Relaxed);
    unsafe {
        let _ = AddClipboardFormatListener(hwnd);
    }
    media::spawn();
    audio::spawn();
    system::spawn();
    bluetooth::spawn();
    notifications::spawn();
    calendar::spawn();
    input::spawn();
}

pub fn stop_all_watchers() {
    STOP_FLAG.store(true, Ordering::Relaxed);
}
