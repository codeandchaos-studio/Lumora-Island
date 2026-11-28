use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CAPITAL, VK_NUMLOCK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, HHOOK, KBDLLHOOKSTRUCT, MSG, PM_REMOVE, PeekMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYUP,
    WM_SYSKEYUP,
};

use crate::state::GLOBAL_STATE;
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(keyboard_hook_loop);
}

unsafe extern "system" fn ll_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && (wparam.0 as u32 == WM_KEYUP || wparam.0 as u32 == WM_SYSKEYUP) {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.vkCode == VK_CAPITAL.0 as u32 {
            let caps_on = (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0;
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.caps_lock.caps_on = caps_on;
            st.caps_lock.label = if caps_on {
                "Caps Lock ON".to_string()
            } else {
                "Caps Lock OFF".to_string()
            };
            st.caps_lock.until = Some(Instant::now() + Duration::from_millis(1400));
        } else if kb.vkCode == VK_NUMLOCK.0 as u32 {
            let num_on = (GetKeyState(VK_NUMLOCK.0 as i32) & 1) != 0;
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.caps_lock.num_on = num_on;
            st.caps_lock.label = if num_on {
                "Num Lock ON".to_string()
            } else {
                "Num Lock OFF".to_string()
            };
            st.caps_lock.until = Some(Instant::now() + Duration::from_millis(1400));
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

fn keyboard_hook_loop() {
    unsafe {
        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0) else {
            return;
        };
        let mut msg = MSG::default();
        while !should_stop() {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(35));
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}
