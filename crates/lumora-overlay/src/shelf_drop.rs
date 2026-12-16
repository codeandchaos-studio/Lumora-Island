use std::ffi::{OsStr, c_void};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumora_core::{ShelfItem, storage};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, DV_E_FORMATETC, E_NOINTERFACE, E_NOTIMPL, HWND, POINTL, S_OK,
};
use windows::Win32::System::Com::{
    FORMATETC, IDataObject, IDataObject_Vtbl, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Vtbl,
    IDropTarget, IDropTarget_Vtbl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};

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

pub fn start_drag_out_file(path: &str) {
    if !std::path::Path::new(path).exists() {
        return;
    }
    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();
    let df_size = std::mem::size_of::<DROPFILES>();
    let mut buf = vec![0u8; df_size + wide.len() * 2];
    let df = DROPFILES {
        pFiles: df_size as u32,
        pt: windows::Win32::Foundation::POINT { x: 0, y: 0 },
        fNC: BOOL(0),
        fWide: BOOL(1),
    };
    unsafe {
        std::ptr::copy_nonoverlapping(&df as *const DROPFILES as *const u8, buf.as_mut_ptr(), df_size);
        std::ptr::copy_nonoverlapping(
            wide.as_ptr() as *const u8,
            buf.as_mut_ptr().add(df_size),
            wide.len() * 2,
        );
    }
    perform_drag_out(CF_HDROP_ID, buf);
}

pub fn start_drag_out_text(text: &str) {
    if text.trim().is_empty() {
        return;
    }
    let wide: Vec<u16> = OsStr::new(text).encode_wide().chain(Some(0)).collect();
    let mut buf = vec![0u8; wide.len() * 2];
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, buf.as_mut_ptr(), buf.len());
    }
    perform_drag_out(13 /* CF_UNICODETEXT */, buf);
}

#[repr(C)]
struct OutDataObject {
    vtable: *const IDataObject_Vtbl,
    ref_count: std::sync::atomic::AtomicU32,
    cf: u16,
    payload: Vec<u8>,
}

#[repr(C)]
struct OutDropSource {
    vtable: *const IDropSource_Vtbl,
}

unsafe impl Sync for OutDropSource {}

static OUT_DATA_VTBL: IDataObject_Vtbl = IDataObject_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: out_do_qi,
        AddRef: out_do_addref,
        Release: out_do_release,
    },
    GetData: out_do_get_data,
    GetDataHere: out_do_get_data_here,
    QueryGetData: out_do_query_get_data,
    GetCanonicalFormatEtc: out_do_canon,
    SetData: out_do_set_data,
    EnumFormatEtc: out_do_enum_fmt,
    DAdvise: out_do_dadvise,
    DUnadvise: out_do_dunadvise,
    EnumDAdvise: out_do_enum_dadvise,
};

static OUT_SRC_VTBL: IDropSource_Vtbl = IDropSource_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: out_src_qi,
        AddRef: dt_add_ref,
        Release: dt_release,
    },
    QueryContinueDrag: out_src_query_continue,
    GiveFeedback: out_src_give_feedback,
};

static OUT_SRC_INSTANCE: OutDropSource = OutDropSource {
    vtable: &OUT_SRC_VTBL,
};

unsafe extern "system" fn out_do_qi(
    this: *mut c_void,
    iid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if iid.is_null() || ppv.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IUnknown::IID || *iid == IDataObject::IID {
        out_do_addref(this);
        *ppv = this;
        return S_OK;
    }
    *ppv = std::ptr::null_mut();
    E_NOINTERFACE
}

unsafe extern "system" fn out_do_addref(this: *mut c_void) -> u32 {
    (*(this as *mut OutDataObject))
        .ref_count
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1
}

unsafe extern "system" fn out_do_release(this: *mut c_void) -> u32 {
    let prev = (*(this as *mut OutDataObject))
        .ref_count
        .fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    if prev == 1 {
        drop(Box::from_raw(this as *mut OutDataObject));
    }
    prev.saturating_sub(1)
}

unsafe extern "system" fn out_do_query_get_data(
    this: *mut c_void,
    pformatetc: *const FORMATETC,
) -> HRESULT {
    if pformatetc.is_null() {
        return DV_E_FORMATETC;
    }
    let obj = &*(this as *const OutDataObject);
    let fmt = &*pformatetc;
    if fmt.cfFormat == obj.cf && (fmt.tymed & (TYMED_HGLOBAL.0 as u32)) != 0 {
        S_OK
    } else {
        DV_E_FORMATETC
    }
}

unsafe extern "system" fn out_do_get_data(
    this: *mut c_void,
    pformatetc: *const FORMATETC,
    pmedium: *mut STGMEDIUM,
) -> HRESULT {
    if pformatetc.is_null() || pmedium.is_null() {
        return DV_E_FORMATETC;
    }
    let obj = &*(this as *const OutDataObject);
    let fmt = &*pformatetc;
    if fmt.cfFormat != obj.cf || (fmt.tymed & (TYMED_HGLOBAL.0 as u32)) == 0 {
        return DV_E_FORMATETC;
    }
    let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, obj.payload.len()) else {
        return DV_E_FORMATETC;
    };
    let locked = GlobalLock(hmem);
    if locked.is_null() {
        return DV_E_FORMATETC;
    }
    std::ptr::copy_nonoverlapping(obj.payload.as_ptr(), locked as *mut u8, obj.payload.len());
    let _ = GlobalUnlock(hmem);
    (*pmedium).tymed = TYMED_HGLOBAL.0 as u32;
    (*pmedium).u.hGlobal = hmem;
    (*pmedium).pUnkForRelease = std::mem::ManuallyDrop::new(None);
    S_OK
}

unsafe extern "system" fn out_do_get_data_here(
    _this: *mut c_void,
    _pformatetc: *const FORMATETC,
    _pmedium: *mut STGMEDIUM,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_canon(
    _this: *mut c_void,
    _in: *const FORMATETC,
    _out: *mut FORMATETC,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_set_data(
    _this: *mut c_void,
    _fmt: *const FORMATETC,
    _med: *const STGMEDIUM,
    _rel: BOOL,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_enum_fmt(
    _this: *mut c_void,
    _dir: u32,
    _out: *mut *mut c_void,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_dadvise(
    _this: *mut c_void,
    _fmt: *const FORMATETC,
    _advf: u32,
    _sink: *mut c_void,
    _conn: *mut u32,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_dunadvise(_this: *mut c_void, _conn: u32) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn out_do_enum_dadvise(
    _this: *mut c_void,
    _out: *mut *mut c_void,
) -> HRESULT {
    E_NOTIMPL
}

unsafe extern "system" fn out_src_qi(
    this: *mut c_void,
    iid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if iid.is_null() || ppv.is_null() {
        return E_NOINTERFACE;
    }
    if *iid == IUnknown::IID || *iid == IDropSource::IID {
        *ppv = this;
        return S_OK;
    }
    *ppv = std::ptr::null_mut();
    E_NOINTERFACE
}

unsafe extern "system" fn out_src_query_continue(
    _this: *mut c_void,
    f_escape_pressed: BOOL,
    grf_key_state: MODIFIERKEYS_FLAGS,
) -> HRESULT {
    const DRAGDROP_S_DROP: HRESULT = HRESULT(0x0004_0100);
    const DRAGDROP_S_CANCEL: HRESULT = HRESULT(0x0004_0101);
    if f_escape_pressed.as_bool() {
        return DRAGDROP_S_CANCEL;
    }
    // MK_LBUTTON = 0x0001
    if (grf_key_state.0 & 0x0001) == 0 {
        return DRAGDROP_S_DROP;
    }
    S_OK
}

unsafe extern "system" fn out_src_give_feedback(
    _this: *mut c_void,
    _dw_effect: DROPEFFECT,
) -> HRESULT {
    HRESULT(0x0004_0102) // DRAGDROP_S_USEDEFAULTCURSORS
}

fn perform_drag_out(cf: u16, payload: Vec<u8>) {
    unsafe {
        let obj = Box::into_raw(Box::new(OutDataObject {
            vtable: &OUT_DATA_VTBL,
            ref_count: std::sync::atomic::AtomicU32::new(1),
            cf,
            payload,
        }));
        let data_obj = std::mem::ManuallyDrop::new(IDataObject::from_raw(obj as *mut c_void));
        let src_ptr = &OUT_SRC_INSTANCE as *const OutDropSource as *mut c_void;
        let drop_src = std::mem::ManuallyDrop::new(IDropSource::from_raw(src_ptr));
        let mut effect = DROPEFFECT_NONE;
        let _ = DoDragDrop(&*data_obj, &*drop_src, DROPEFFECT_COPY, &mut effect);
        out_do_release(obj as *mut c_void);
    }
}
