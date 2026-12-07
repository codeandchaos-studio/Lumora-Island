use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use lumora_core::{
    APP_DATA_DIR_NAME, INSTALL_DIR_NAME, PRODUCT_NAME, PRODUCT_VERSION, STUDIO_NAME,
    UNINSTALL_REG_SUBKEY, storage,
};
use serde::{Deserialize, Serialize};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellLinkW,
    SIGDN_FILESYSPATH, ShellLink,
};

include!(concat!(env!("OUT_DIR"), "/payloads.rs"));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallOptions {
    pub install_dir: String,
    pub desktop_shortcut: bool,
    pub start_menu: bool,
    pub launch_at_startup: bool,
    pub start_now: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            install_dir: default_install_dir().to_string_lossy().to_string(),
            desktop_shortcut: true,
            start_menu: true,
            launch_at_startup: true,
            start_now: true,
        }
    }
}

pub fn is_already_installed() -> bool {
    if let Some(dir) = read_registered_install_dir() {
        return dir.join("lumora-overlay.exe").exists() || dir.join("lumora-control.exe").exists();
    }
    let def = default_install_dir();
    def.join("lumora-overlay.exe").exists() || def.join("lumora-control.exe").exists()
}

pub fn default_install_dir() -> PathBuf {
    if let Some(existing) = read_registered_install_dir() {
        return existing;
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("Programs").join(INSTALL_DIR_NAME)
    } else {
        PathBuf::from(r"C:\Program Files").join(INSTALL_DIR_NAME)
    }
}

pub fn active_uninstall_dir() -> PathBuf {
    if let Some(reg_dir) = read_registered_install_dir() {
        return reg_dir;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join("lumora-overlay.exe").exists() || parent.join("lumora-control.exe").exists() {
                return parent.to_path_buf();
            }
        }
    }
    default_install_dir()
}

pub fn estimated_required_bytes() -> u64 {
    let o = EMBEDDED_OVERLAY.map(|b| b.len() as u64).unwrap_or(1_300_000);
    let c = EMBEDDED_CONTROL.map(|b| b.len() as u64).unwrap_or(1_700_000);
    let self_sz = std::env::current_exe()
        .ok()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(3_400_000);
    o + c + self_sz
}

pub fn available_disk_bytes(path_str: &str) -> u64 {
    let mut check = PathBuf::from(path_str);
    while !check.exists() {
        if !check.pop() {
            break;
        }
    }
    let target = if check.as_os_str().is_empty() {
        PathBuf::from(r"C:\")
    } else {
        check
    };
    let wide = to_wide(&target.to_string_lossy());
    let mut free_avail = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_avail),
            None,
            None,
        )
        .is_ok()
        {
            return free_avail;
        }
    }
    0
}

pub fn pick_install_folder(initial: &str) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let title = to_wide("Select Lumora Island Install Folder");
        let _ = dialog.SetTitle(PCWSTR(title.as_ptr()));
        let _ = initial;
        if dialog.Show(None).is_err() {
            CoUninitialize();
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let mut len = 0usize;
        while *pwstr.0.add(len) != 0 {
            len += 1;
        }
        let raw = String::from_utf16_lossy(std::slice::from_raw_parts(pwstr.0, len));
        CoTaskMemFree(Some(pwstr.0.cast()));
        CoUninitialize();

        let p = PathBuf::from(&raw);
        let final_dir = if p
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(INSTALL_DIR_NAME))
            .unwrap_or(false)
        {
            p
        } else {
            p.join(INSTALL_DIR_NAME)
        };
        Some(final_dir.to_string_lossy().to_string())
    }
}

fn read_registered_install_dir() -> Option<PathBuf> {
    unsafe {
        let subkey = to_wide(UNINSTALL_REG_SUBKEY);
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let val_name = to_wide("InstallLocation");
        let mut buf = [0u16; 512];
        let mut bytes_len = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes_len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok && bytes_len >= 2 {
            let chars = (bytes_len as usize / 2).saturating_sub(1);
            let s = String::from_utf16_lossy(&buf[..chars]);
            if !s.trim().is_empty() {
                return Some(PathBuf::from(s));
            }
        }
        None
    }
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(|u| PathBuf::from(u).join("Desktop").join("Lumora Island.lnk"))
}

fn start_menu_dir() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Lumora Island"))
}

pub fn perform_install<F: FnMut(f32, &str, &str)>(
    opts: &InstallOptions,
    mut on_progress: F,
) -> Result<PathBuf, String> {
    on_progress(0.12, "Preparing workspace", "Stopping any active Lumora Island instances...");
    stop_running_processes();

    let install_dir = if opts.install_dir.trim().is_empty() {
        default_install_dir()
    } else {
        PathBuf::from(opts.install_dir.trim())
    };
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed creating install directory: {e}"))?;

    on_progress(0.28, "Deploying Notch", "Installing Lumora Notch executable...");
    let overlay_dst = install_dir.join("lumora-overlay.exe");
    write_payload_or_adjacent(EMBEDDED_OVERLAY, "lumora-overlay.exe", &overlay_dst)?;

    on_progress(0.52, "Deploying Control Center", "Installing Control Center executable...");
    let control_dst = install_dir.join("lumora-control.exe");
    write_payload_or_adjacent(EMBEDDED_CONTROL, "lumora-control.exe", &control_dst)?;

    let ico_dst = install_dir.join("lumora.ico");
    if let Some(ico_bytes) = EMBEDDED_ICO {
        let _ = fs::write(&ico_dst, ico_bytes);
    }

    on_progress(0.68, "Syncing User Data", "Initializing lumora_data.json without overwriting saved settings...");
    let _ = storage::ensure_user_data_initialized();

    on_progress(0.76, "Configuring Uninstaller", "Installing Lumora Uninstaller...");
    let uninst_dst = install_dir.join("LumoraUninstall.exe");
    if let Ok(self_exe) = std::env::current_exe() {
        fs::copy(&self_exe, &uninst_dst)
            .map_err(|e| format!("Failed installing uninstaller: {e}"))?;
    }

    on_progress(0.86, "Creating Shortcuts", "Adding Desktop and Start Menu entries...");
    let icon_ref = if ico_dst.exists() { &ico_dst } else { &control_dst };
    if opts.desktop_shortcut {
        if let Some(lnk) = desktop_shortcut_path() {
            let _ = create_shortcut(
                &lnk,
                &control_dst,
                "",
                &install_dir,
                icon_ref,
                "Lumora Island Control Center",
            );
        }
    }
    if opts.start_menu {
        if let Some(sm_dir) = start_menu_dir() {
            let _ = fs::create_dir_all(&sm_dir);
            let _ = create_shortcut(
                &sm_dir.join("Lumora Island.lnk"),
                &control_dst,
                "",
                &install_dir,
                icon_ref,
                "Lumora Island Control Center",
            );
            let _ = create_shortcut(
                &sm_dir.join("Uninstall Lumora Island.lnk"),
                &uninst_dst,
                "--uninstall",
                &install_dir,
                icon_ref,
                "Uninstall Lumora Island",
            );
        }
    }

    on_progress(0.94, "Finalizing Registration", "Registering Windows Apps & sign-in launch...");
    register_uninstall_entry(&install_dir, &uninst_dst, icon_ref)?;
    let _ = storage::sync_startup_registry(
        opts.launch_at_startup,
        Some(&overlay_dst.to_string_lossy()),
    );

    if opts.start_now {
        on_progress(0.98, "Activating Notch", "Starting Lumora Island beneath display bezel...");
        let _ = std::process::Command::new(&overlay_dst).spawn();
        std::thread::sleep(std::time::Duration::from_millis(220));
    }

    on_progress(1.0, "Complete", "Lumora Island is installed and ready.");
    Ok(install_dir)
}

pub fn perform_uninstall<F: FnMut(f32, &str, &str)>(
    remove_user_data: bool,
    mut on_progress: F,
) -> Result<(), String> {
    let install_dir = active_uninstall_dir();

    on_progress(0.18, "Stopping Services", "Closing running Notch and Control Center instances...");
    stop_running_processes();

    on_progress(0.42, "Cleaning Integration", "Removing Windows shortcuts, startup entry, and registry...");
    let _ = storage::sync_startup_registry(false, None);
    if let Some(lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    if let Some(sm_dir) = start_menu_dir() {
        let _ = fs::remove_dir_all(sm_dir);
    }
    unregister_uninstall_entry();

    on_progress(0.70, "Removing Binaries", "Deleting installed Lumora Island executables...");
    for file in ["lumora-overlay.exe", "lumora-control.exe", "lumora.ico"] {
        let p = install_dir.join(file);
        if p.exists() {
            let _ = fs::remove_file(p);
        }
    }

    if remove_user_data {
        on_progress(0.86, "Clearing Preferences", "Removing saved configuration files...");
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let data_dir = PathBuf::from(local).join(APP_DATA_DIR_NAME);
            let _ = fs::remove_dir_all(data_dir);
        }
    }

    on_progress(0.96, "Finalizing", "Scheduling final folder cleanup...");
    schedule_self_cleanup(&install_dir);

    on_progress(1.0, "Complete", "Lumora Island has been completely removed.");
    Ok(())
}

fn retry_fs_op<F: FnMut() -> std::io::Result<()>>(mut f: F, label: &str) -> Result<(), String> {
    let mut last_err = None;
    for _ in 0..8 {
        match f() {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(160));
            }
        }
    }
    Err(format!(
        "{label}: {}",
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

fn write_payload_or_adjacent(
    embedded: Option<&'static [u8]>,
    filename: &str,
    dst: &Path,
) -> Result<(), String> {
    if let Some(bytes) = embedded {
        return retry_fs_op(|| fs::write(dst, bytes), &format!("Failed writing {}", dst.display()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let adj = dir.join(filename);
            if adj.exists() {
                return retry_fs_op(
                    || fs::copy(&adj, dst).map(|_| ()),
                    &format!("Failed copying {}", adj.display()),
                );
            }
        }
    }
    Err(format!(
        "Missing payload for {filename}. Stage release payloads before bundling setup."
    ))
}

fn stop_running_processes() {
    for proc_name in ["lumora-overlay.exe", "lumora-control.exe", "LumoraIsland-Portable.exe"] {
        let _ = std::process::Command::new("taskkill")
            .args(["/IM", proc_name, "/F"])
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(380));
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn create_shortcut(
    lnk_path: &Path,
    target: &Path,
    args: &str,
    work_dir: &Path,
    icon_path: &Path,
    desc: &str,
) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("IShellLinkW init failed: {e}"))?;
        let _ = link.SetPath(PCWSTR(to_wide(&target.to_string_lossy()).as_ptr()));
        if !args.is_empty() {
            let _ = link.SetArguments(PCWSTR(to_wide(args).as_ptr()));
        }
        let _ = link.SetWorkingDirectory(PCWSTR(to_wide(&work_dir.to_string_lossy()).as_ptr()));
        let _ = link.SetIconLocation(PCWSTR(to_wide(&icon_path.to_string_lossy()).as_ptr()), 0);
        let _ = link.SetDescription(PCWSTR(to_wide(desc).as_ptr()));

        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("IPersistFile cast failed: {e}"))?;
        let res = persist
            .Save(PCWSTR(to_wide(&lnk_path.to_string_lossy()).as_ptr()), true)
            .map_err(|e| format!("Shortcut save failed: {e}"));
        CoUninitialize();
        res
    }
}

fn register_uninstall_entry(
    install_dir: &Path,
    uninst_exe: &Path,
    icon_path: &Path,
) -> Result<(), String> {
    unsafe {
        let subkey = to_wide(UNINSTALL_REG_SUBKEY);
        let mut hkey = Default::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return Err("Failed opening Windows Uninstall registry key".to_string());
        }

        let set_sz = |name: &str, val: &str| {
            let wname = to_wide(name);
            let wval = to_wide(val);
            let bytes = std::slice::from_raw_parts(wval.as_ptr() as *const u8, wval.len() * 2);
            let _ = RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), 0, REG_SZ, Some(bytes));
        };
        let set_dw = |name: &str, val: u32| {
            let wname = to_wide(name);
            let bytes = val.to_le_bytes();
            let _ = RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), 0, REG_DWORD, Some(&bytes));
        };

        set_sz("DisplayName", PRODUCT_NAME);
        set_sz("Publisher", STUDIO_NAME);
        set_sz("DisplayVersion", PRODUCT_VERSION);
        set_sz("InstallLocation", &install_dir.to_string_lossy());
        set_sz("DisplayIcon", &icon_path.to_string_lossy());
        set_sz(
            "UninstallString",
            &format!("\"{}\" --uninstall", uninst_exe.to_string_lossy()),
        );
        set_dw("NoModify", 1);
        set_dw("NoRepair", 1);

        let _ = RegCloseKey(hkey);
        Ok(())
    }
}

fn unregister_uninstall_entry() {
    unsafe {
        let subkey = to_wide(UNINSTALL_REG_SUBKEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()));
    }
}

fn schedule_self_cleanup(install_dir: &Path) {
    if let Ok(self_exe) = std::env::current_exe() {
        let cmd = format!(
            "ping 127.0.0.1 -n 3 > nul & del /F /Q \"{}\" & rmdir /Q \"{}\"",
            self_exe.display(),
            install_dir.display()
        );
        let _ = std::process::Command::new("cmd")
            .args(["/C", &cmd])
            .spawn();
    }
}
