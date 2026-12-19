//! Encrypted local secret storage via Windows Credential Manager (advapi32.dll).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

const CRED_TYPE_GENERIC: u32 = 1;
const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

#[repr(C)]
struct CredentialW {
    flags: u32,
    type_: u32,
    target_name: *mut u16,
    comment: *mut u16,
    last_written_low: u32,
    last_written_high: u32,
    credential_blob_size: u32,
    credential_blob: *mut u8,
    persist: u32,
    attribute_count: u32,
    attributes: *mut std::ffi::c_void,
    target_alias: *mut u16,
    user_name: *mut u16,
}

#[cfg(windows)]
#[link(name = "advapi32")]
extern "system" {
    fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
    fn CredReadW(
        target_name: *const u16,
        type_: u32,
        flags: u32,
        credential: *mut *mut CredentialW,
    ) -> i32;
    fn CredFree(buffer: *mut std::ffi::c_void);
    fn CredDeleteW(target_name: *const u16, type_: u32, flags: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn target_for(service_key: &str) -> String {
    format!("LumoraIsland:{service_key}")
}

pub fn save_secret(service_key: &str, secret: &str) -> bool {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return delete_secret(service_key);
    }
    #[cfg(windows)]
    unsafe {
        let mut target = wide(&target_for(service_key));
        let mut user = wide("LumoraIsland");
        let mut blob = trimmed.as_bytes().to_vec();
        let cred = CredentialW {
            flags: 0,
            type_: CRED_TYPE_GENERIC,
            target_name: target.as_mut_ptr(),
            comment: null_mut(),
            last_written_low: 0,
            last_written_high: 0,
            credential_blob_size: blob.len() as u32,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: null_mut(),
            target_alias: null_mut(),
            user_name: user.as_mut_ptr(),
        };
        CredWriteW(&cred as *const CredentialW, 0) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = (service_key, trimmed);
        false
    }
}

pub fn load_secret(service_key: &str) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        let target = wide(&target_for(service_key));
        let mut p_cred: *mut CredentialW = null_mut();
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p_cred) == 0 || p_cred.is_null() {
            return None;
        }
        let len = (*p_cred).credential_blob_size as usize;
        let ptr = (*p_cred).credential_blob;
        let out = if !ptr.is_null() && len > 0 {
            let slice = std::slice::from_raw_parts(ptr, len);
            String::from_utf8(slice.to_vec()).ok()
        } else {
            None
        };
        CredFree(p_cred.cast());
        out
    }
    #[cfg(not(windows))]
    {
        let _ = service_key;
        None
    }
}

pub fn delete_secret(service_key: &str) -> bool {
    #[cfg(windows)]
    unsafe {
        let target = wide(&target_for(service_key));
        CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) != 0 || null::<u16>().is_null()
    }
    #[cfg(not(windows))]
    {
        let _ = service_key;
        false
    }
}

pub fn has_secret(service_key: &str) -> bool {
    load_secret(service_key).is_some()
}
