use std::path::Path;

#[derive(Debug, Clone)]
pub struct ReleaseUpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub setup_url: Option<String>,
    pub portable_url: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next()?.parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_release_json(current_version: &str, json_body: &str) -> Option<ReleaseUpdateInfo> {
    let v: serde_json::Value = serde_json::from_str(json_body).ok()?;
    let tag = v.get("tag_name")?.as_str()?.trim().to_string();
    let clean_ver = tag.trim_start_matches(['v', 'V']).to_string();
    if !is_newer_version(current_version, &clean_ver) {
        return None;
    }

    let mut setup_url = None;
    let mut portable_url = None;
    if let Some(assets) = v.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if name.starts_with("LumoraIsland-Setup-") && name.ends_with(".exe") {
                setup_url = Some(url.to_string());
            } else if name.starts_with("LumoraIsland-Portable-") && name.ends_with(".exe") {
                portable_url = Some(url.to_string());
            }
        }
    }

    Some(ReleaseUpdateInfo {
        version: clean_ver,
        tag_name: tag,
        setup_url,
        portable_url,
    })
}

#[cfg(windows)]
mod winhttp {
    use std::ffi::{OsStr, c_void};
    use std::fs::File;
    use std::io::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{PCSTR, PCWSTR};

    type HInternet = *mut c_void;

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_OPTION_REDIRECT_POLICY: u32 = 88;
    const WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS: u32 = 2;
    const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;

    type FnWinHttpOpen = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, u32) -> HInternet;
    type FnWinHttpConnect = unsafe extern "system" fn(HInternet, PCWSTR, u16, u32) -> HInternet;
    type FnWinHttpOpenRequest =
        unsafe extern "system" fn(HInternet, PCWSTR, PCWSTR, PCWSTR, PCWSTR, *const PCWSTR, u32) -> HInternet;
    type FnWinHttpSendRequest =
        unsafe extern "system" fn(HInternet, PCWSTR, u32, *const c_void, u32, u32, usize) -> i32;
    type FnWinHttpReceiveResponse = unsafe extern "system" fn(HInternet, *mut c_void) -> i32;
    type FnWinHttpReadData =
        unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut u32) -> i32;
    type FnWinHttpQueryHeaders =
        unsafe extern "system" fn(HInternet, u32, PCWSTR, *mut c_void, *mut u32, *mut u32) -> i32;
    type FnWinHttpSetOption =
        unsafe extern "system" fn(HInternet, u32, *const c_void, u32) -> i32;
    type FnWinHttpCloseHandle = unsafe extern "system" fn(HInternet) -> i32;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn split_https_url(url: &str) -> Result<(String, u16, String), String> {
        let rest = url
            .strip_prefix("https://")
            .ok_or_else(|| "Only HTTPS URLs are supported".to_string())?;
        let (host_port, path) = match rest.find('/') {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, "/"),
        };
        let (host, port) = match host_port.find(':') {
            Some(pos) => (
                host_port[..pos].to_string(),
                host_port[pos + 1..].parse::<u16>().unwrap_or(443),
            ),
            None => (host_port.to_string(), 443),
        };
        Ok((host, port, path.to_string()))
    }

    struct WinHttpApi {
        open: FnWinHttpOpen,
        connect: FnWinHttpConnect,
        open_req: FnWinHttpOpenRequest,
        send_req: FnWinHttpSendRequest,
        recv_resp: FnWinHttpReceiveResponse,
        read_data: FnWinHttpReadData,
        query_headers: FnWinHttpQueryHeaders,
        set_option: FnWinHttpSetOption,
        close: FnWinHttpCloseHandle,
    }

    impl WinHttpApi {
        unsafe fn load() -> Result<Self, String> {
            let dll = wide("winhttp.dll");
            let hmod = LoadLibraryW(PCWSTR(dll.as_ptr()))
                .map_err(|_| "Failed loading winhttp.dll".to_string())?;
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let addr = GetProcAddress(hmod, PCSTR(concat!($name, "\0").as_ptr()))
                        .ok_or_else(|| format!("Missing WinHTTP symbol: {}", $name))?;
                    std::mem::transmute::<_, $ty>(addr)
                }};
            }
            Ok(Self {
                open: sym!("WinHttpOpen", FnWinHttpOpen),
                connect: sym!("WinHttpConnect", FnWinHttpConnect),
                open_req: sym!("WinHttpOpenRequest", FnWinHttpOpenRequest),
                send_req: sym!("WinHttpSendRequest", FnWinHttpSendRequest),
                recv_resp: sym!("WinHttpReceiveResponse", FnWinHttpReceiveResponse),
                read_data: sym!("WinHttpReadData", FnWinHttpReadData),
                query_headers: sym!("WinHttpQueryHeaders", FnWinHttpQueryHeaders),
                set_option: sym!("WinHttpSetOption", FnWinHttpSetOption),
                close: sym!("WinHttpCloseHandle", FnWinHttpCloseHandle),
            })
        }
    }

    pub fn https_get_bytes(
        url: &str,
        extra_headers: &str,
        dest_file: Option<&Path>,
        mut on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<Vec<u8>, String> {
        let (host, port, path) = split_https_url(url)?;
        unsafe {
            let api = WinHttpApi::load()?;
            let ua = wide("LumoraIsland/2.0");
            let session = (api.open)(
                PCWSTR(ua.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if session.is_null() {
                return Err("WinHttpOpen failed".to_string());
            }

            let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
            let _ = (api.set_option)(
                session,
                WINHTTP_OPTION_REDIRECT_POLICY,
                &policy as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );

            let host_w = wide(&host);
            let conn = (api.connect)(session, PCWSTR(host_w.as_ptr()), port, 0);
            if conn.is_null() {
                (api.close)(session);
                return Err("WinHttpConnect failed".to_string());
            }

            let verb_w = wide("GET");
            let path_w = wide(&path);
            let req = (api.open_req)(
                conn,
                PCWSTR(verb_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if req.is_null() {
                (api.close)(conn);
                (api.close)(session);
                return Err("WinHttpOpenRequest failed".to_string());
            }

            let hdr_w = wide(extra_headers);
            let hdr_ptr = if extra_headers.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(hdr_w.as_ptr())
            };
            let hdr_len = if extra_headers.is_empty() { 0 } else { u32::MAX };

            if (api.send_req)(req, hdr_ptr, hdr_len, std::ptr::null(), 0, 0, 0) == 0
                || (api.recv_resp)(req, std::ptr::null_mut()) == 0
            {
                (api.close)(req);
                (api.close)(conn);
                (api.close)(session);
                return Err("Network request failed".to_string());
            }

            let mut status_code: u32 = 0;
            let mut status_sz = std::mem::size_of::<u32>() as u32;
            let _ = (api.query_headers)(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                &mut status_code as *mut u32 as *mut c_void,
                &mut status_sz,
                std::ptr::null_mut(),
            );
            if status_code >= 400 {
                (api.close)(req);
                (api.close)(conn);
                (api.close)(session);
                return Err(format!("HTTP status {status_code}"));
            }

            let mut total_len_val: u32 = 0;
            let mut total_sz = std::mem::size_of::<u32>() as u32;
            let total_opt = if (api.query_headers)(
                req,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                &mut total_len_val as *mut u32 as *mut c_void,
                &mut total_sz,
                std::ptr::null_mut(),
            ) != 0
                && total_len_val > 0
            {
                Some(total_len_val as u64)
            } else {
                None
            };

            let mut file = match dest_file {
                Some(p) => Some(File::create(p).map_err(|e| format!("Failed creating output: {e}"))?),
                None => None,
            };
            let mut out = Vec::new();
            let mut buf = [0u8; 32 * 1024];
            let mut downloaded: u64 = 0;

            loop {
                let mut read = 0u32;
                if (api.read_data)(req, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) == 0 {
                    break;
                }
                if read == 0 {
                    break;
                }
                let slice = &buf[..read as usize];
                if let Some(ref mut f) = file {
                    if let Err(e) = f.write_all(slice) {
                        (api.close)(req);
                        (api.close)(conn);
                        (api.close)(session);
                        return Err(format!("Failed writing download: {e}"));
                    }
                } else {
                    out.extend_from_slice(slice);
                }
                downloaded += read as u64;
                on_progress(downloaded, total_opt);
            }

            if let Some(ref mut f) = file {
                let _ = f.sync_all();
            }

            (api.close)(req);
            (api.close)(conn);
            (api.close)(session);
            Ok(out)
        }
    }
}

pub fn check_latest_github_release(current_version: &str) -> Option<ReleaseUpdateInfo> {
    #[cfg(windows)]
    {
        let body = fetch_https_text_with_headers(
            crate::brand::GITHUB_RELEASES_API,
            "Accept: application/vnd.github+json\r\n",
        )
        .ok()?;
        parse_release_json(current_version, &body)
    }
    #[cfg(not(windows))]
    {
        let _ = current_version;
        None
    }
}

pub fn fetch_https_text(url: &str) -> Result<String, String> {
    fetch_https_text_with_headers(url, "")
}

pub fn fetch_https_text_with_headers(url: &str, extra_headers: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let bytes = winhttp::https_get_bytes(url, extra_headers, None, |_, _| {})?;
        String::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8 response: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = (url, extra_headers);
        Err("Unsupported platform".to_string())
    }
}

pub fn url_encode_query(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for b in raw.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn download_update_binary(
    url: &str,
    dest_path: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    #[cfg(windows)]
    {
        winhttp::https_get_bytes(url, "", Some(dest_path), |d, t| on_progress(d, t))?;
        let head = std::fs::read(dest_path).map_err(|e| format!("Failed reading update file: {e}"))?;
        if head.len() < 64 || &head[0..2] != b"MZ" {
            let _ = std::fs::remove_file(dest_path);
            return Err("Downloaded file is not a valid Windows executable".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (url, dest_path);
        on_progress(0, None);
        Err("Unsupported platform".to_string())
    }
}
