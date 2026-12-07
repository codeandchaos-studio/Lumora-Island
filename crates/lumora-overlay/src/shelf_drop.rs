use std::ffi::{OsStr, c_void};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{ShelfItem, storage};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};
use windows::Win32::Foundation::{E_NOINTERFACE, HWND, POINTL, S_OK};
use windows::Win32::System::Com::{FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Vtbl, OleInitialize,
    RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

use crate::state::GLOBAL_STATE;

pub static DRAG_WOKEN: AtomicBool = AtomicBool::new(false);

const CF_HDROP_ID: u16 = 15;

#[repr(C)]
struct StaticDropTarget {
    vtable: *const IDropTarget_Vtbl,
}

unsafe impl Sync for StaticDropTarget {}

static DROP_TARGET_VTBL: IDropTarget_Vtbl = IDropTarget_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: dt_query_interface,
        AddRef: dt_add_ref,
        Release: dt_release,
    },
    DragEnter: dt_drag_enter,
    DragOver: dt_drag_over,
    DragLeave: dt_drag_leave,
    Drop: dt_drop,
};

static DROP_TARGET_INSTANCE: StaticDropTarget = StaticDropTarget {
    vtable: &DROP_TARGET_VTBL,
};

unsafe extern "system" fn dt_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if iid.is_null() || ppv.is_null() {
        return E_NOINTERFACE;
    }
    let req = *iid;
    if req == IUnknown::IID || req == IDropTarget::IID {
        *ppv = this;
        return S_OK;
    }
    *ppv = std::ptr::null_mut();
    E_NOINTERFACE
}

unsafe extern "system" fn dt_add_ref(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn dt_release(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn dt_drag_enter(
    _this: *mut c_void,
    p_data_obj: *mut c_void,
    _grf_key_state: MODIFIERKEYS_FLAGS,
    _pt: POINTL,
    pdw_effect: *mut DROPEFFECT,
) -> HRESULT {
    let mut has_files = false;
    if !p_data_obj.is_null() {
        let obj = std::mem::ManuallyDrop::new(IDataObject::from_raw(p_data_obj));
        let fmt = FORMATETC {
            cfFormat: CF_HDROP_ID,
            ptd: std::ptr::null_mut(),
            dwAspect: 1,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        has_files = obj.QueryGetData(&fmt).is_ok();
    }

    if !pdw_effect.is_null() {
        *pdw_effect = if has_files { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
    }
    if has_files && storage::load_settings().drag_to_wake_shelf {
        DRAG_WOKEN.store(true, Ordering::Relaxed);
    }
    S_OK
}

unsafe extern "system" fn dt_drag_over(
    _this: *mut c_void,
    _grf_key_state: MODIFIERKEYS_FLAGS,
    _pt: POINTL,
    pdw_effect: *mut DROPEFFECT,
) -> HRESULT {
    if !pdw_effect.is_null() {
        *pdw_effect = if DRAG_WOKEN.load(Ordering::Relaxed) {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
    S_OK
}

unsafe extern "system" fn dt_drag_leave(_this: *mut c_void) -> HRESULT {
    DRAG_WOKEN.store(false, Ordering::Relaxed);
    S_OK
}

unsafe extern "system" fn dt_drop(
    _this: *mut c_void,
    p_data_obj: *mut c_void,
    _grf_key_state: MODIFIERKEYS_FLAGS,
    _pt: POINTL,
    pdw_effect: *mut DROPEFFECT,
) -> HRESULT {
    DRAG_WOKEN.store(false, Ordering::Relaxed);

    let mut dropped_paths = Vec::new();
    if !p_data_obj.is_null() {
        let obj = std::mem::ManuallyDrop::new(IDataObject::from_raw(p_data_obj));
        let fmt = FORMATETC {
            cfFormat: CF_HDROP_ID,
            ptd: std::ptr::null_mut(),
            dwAspect: 1,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        if let Ok(mut stg) = obj.GetData(&fmt) {
            let hdrop = HDROP(stg.u.hGlobal.0);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let read = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if read > 0 {
                        let p = String::from_utf16_lossy(&buf[..read as usize]);
                        dropped_paths.push(PathBuf::from(p));
                    }
                }
            }
            ReleaseStgMedium(&mut stg as *mut STGMEDIUM);
        }
    }

    if !dropped_paths.is_empty() {
        park_paths(&dropped_paths);
        if !pdw_effect.is_null() {
            *pdw_effect = DROPEFFECT_COPY;
        }
    } else if !pdw_effect.is_null() {
        *pdw_effect = DROPEFFECT_NONE;
    }
    S_OK
}

pub fn register_notch_drop_target(hwnd: HWND) {
    unsafe {
        let _ = OleInitialize(None);
        let ptr = &DROP_TARGET_INSTANCE as *const StaticDropTarget as *mut c_void;
        let target = std::mem::ManuallyDrop::new(IDropTarget::from_raw(ptr));
        let _ = RegisterDragDrop(hwnd, &*target);
    }
}

pub fn park_paths(paths: &[PathBuf]) {
    let stack = {
        let st = GLOBAL_STATE.lock().unwrap();
        st.active_shelf_stack.clone()
    };
    let shelf_dir = storage::shelf_dir();
    let _ = fs::create_dir_all(&shelf_dir);

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut data = storage::load_user_data();
    let mut parked_names = Vec::new();

    for src in paths {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("File")
            .to_string();
        let size_bytes = fs::metadata(src).map(|m| m.len()).unwrap_or(0);
        let stored_path = if src.is_file() && size_bytes <= 25 * 1024 * 1024 {
            let copy_dest = shelf_dir.join(&name);
            if fs::copy(src, &copy_dest).is_ok() {
                copy_dest.to_string_lossy().to_string()
            } else {
                src.to_string_lossy().to_string()
            }
        } else {
            src.to_string_lossy().to_string()
        };

        data.shelf_items.insert(
            0,
            ShelfItem {
                name: name.clone(),
                path: stored_path,
                size_bytes,
                stack: stack.clone(),
                added_unix: now_unix,
            },
        );
        parked_names.push(name);
    }

    let _ = storage::save_user_data(&data);

    let label = if parked_names.len() == 1 {
        format!("Parked {}", parked_names[0])
    } else {
        format!("Parked {} files", parked_names.len())
    };
    let mut st = GLOBAL_STATE.lock().unwrap();
    st.parked_shelf.label = label;
    st.parked_shelf.stack = stack;
    st.parked_shelf.until = Some(Instant::now() + Duration::from_millis(1900));
}

pub fn open_shelf_file(path: &str) {
    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    let verb: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOW,
        );
    }
}
