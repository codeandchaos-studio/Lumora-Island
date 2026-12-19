use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use lumora_core::{LumoraUserData, storage};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Debug, Clone)]
pub struct LauncherEntry {
    pub label: String,
    pub subtitle: String,
    pub target: String,
    pub kind: &'static str,
}

static APP_INDEX: LazyLock<Mutex<Vec<LauncherEntry>>> =
    LazyLock::new(|| Mutex::new(build_initial_index()));

fn build_initial_index() -> Vec<LauncherEntry> {
    let mut entries = vec![
        LauncherEntry {
            label: "Task Manager".to_string(),
            subtitle: "System tool".to_string(),
            target: "taskmgr.exe".to_string(),
            kind: "Tool",
        },
        LauncherEntry {
            label: "Display Settings".to_string(),
            subtitle: "Windows Settings".to_string(),
            target: "ms-settings:display".to_string(),
            kind: "Setting",
        },
        LauncherEntry {
            label: "Bluetooth & Devices".to_string(),
            subtitle: "Windows Settings".to_string(),
            target: "ms-settings:bluetooth".to_string(),
            kind: "Setting",
        },
        LauncherEntry {
            label: "Wi-Fi & Network".to_string(),
            subtitle: "Windows Settings".to_string(),
            target: "ms-settings:network-wifi".to_string(),
            kind: "Setting",
        },
        LauncherEntry {
            label: "Sound Settings".to_string(),
            subtitle: "Windows Settings".to_string(),
            target: "ms-settings:sound".to_string(),
            kind: "Setting",
        },
        LauncherEntry {
            label: "Night Light Settings".to_string(),
            subtitle: "Windows Settings".to_string(),
            target: "ms-settings:nightlight".to_string(),
            kind: "Setting",
        },
        LauncherEntry {
            label: "Screenshot Snip".to_string(),
            subtitle: "Capture tool".to_string(),
            target: "ms-screenclip:".to_string(),
            kind: "Tool",
        },
        LauncherEntry {
            label: "File Explorer".to_string(),
            subtitle: "Windows Files".to_string(),
            target: "explorer.exe".to_string(),
            kind: "App",
        },
        LauncherEntry {
            label: "Windows Terminal".to_string(),
            subtitle: "Command shell".to_string(),
            target: "wt.exe".to_string(),
            kind: "App",
        },
        LauncherEntry {
            label: "Notepad".to_string(),
            subtitle: "Text editor".to_string(),
            target: "notepad.exe".to_string(),
            kind: "App",
        },
    ];

    for env_key in ["ProgramData", "APPDATA"] {
        if let Ok(base) = std::env::var(env_key) {
            let start_dir = PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs");
            collect_shortcuts(&start_dir, 0, &mut entries);
        }
    }
    entries.truncate(160);
    entries
}

fn collect_shortcuts(dir: &PathBuf, depth: usize, out: &mut Vec<LauncherEntry>) {
    if depth > 2 || out.len() >= 160 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        if out.len() >= 160 {
            break;
        }
        let path = ent.path();
        if path.is_dir() {
            collect_shortcuts(&path, depth + 1, out);
        } else if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let lower = stem.to_ascii_lowercase();
                if lower.contains("uninstall") || lower.contains("readme") || lower.contains("help") {
                    continue;
                }
                if !out.iter().any(|x| x.label.eq_ignore_ascii_case(stem)) {
                    out.push(LauncherEntry {
                        label: stem.to_string(),
                        subtitle: "Start App".to_string(),
                        target: path.to_string_lossy().to_string(),
                        kind: "App",
                    });
                }
            }
        }
    }
}

pub fn discover_installed_apps() -> Vec<LauncherEntry> {
    APP_INDEX.lock().unwrap().clone()
}

pub fn query_launcher(query: &str, user_data: &LumoraUserData) -> Vec<LauncherEntry> {
    let trimmed = query.trim();
    let index = APP_INDEX.lock().unwrap();

    if trimmed.is_empty() {
        let mut recents: Vec<LauncherEntry> = user_data
            .recent_launches
            .iter()
            .take(10)
            .map(|r| LauncherEntry {
                label: r.label.clone(),
                subtitle: format!("Recent · {}", r.kind),
                target: r.target.clone(),
                kind: "Recent",
            })
            .collect();
        for item in index.iter() {
            if recents.len() >= 10 {
                break;
            }
            if !recents.iter().any(|r| r.target.eq_ignore_ascii_case(&item.target)) {
                recents.push(item.clone());
            }
        }
        return recents;
    }

    let q = trimmed.to_ascii_lowercase();
    let mut matches: Vec<(i32, LauncherEntry)> = Vec::new();
    if let Some(ans) = crate::desktop_tools::eval_math_or_units(trimmed) {
        matches.push((
            -1,
            LauncherEntry {
                label: ans.clone(),
                subtitle: "Calculator & Unit Converter (Click to copy)".to_string(),
                target: format!("copy:{ans}"),
                kind: "Calc",
            },
        ));
    }
    for item in index.iter() {
        let l = item.label.to_ascii_lowercase();
        if l.starts_with(&q) {
            matches.push((0, item.clone()));
        } else if l.contains(&q) || item.subtitle.to_ascii_lowercase().contains(&q) {
            matches.push((1, item.clone()));
        }
    }
    for sf in &user_data.shelf_items {
        if sf.name.to_ascii_lowercase().contains(&q) {
            matches.push((
                1,
                LauncherEntry {
                    label: sf.name.clone(),
                    subtitle: format!("Shelf · {}", sf.stack),
                    target: sf.path.clone(),
                    kind: "File",
                },
            ));
        }
    }
    for cb in &user_data.clipboard_items {
        if cb.text.to_ascii_lowercase().contains(&q) {
            matches.push((
                2,
                LauncherEntry {
                    label: cb.text.chars().take(42).collect(),
                    subtitle: "Clipboard History (Click to copy)".to_string(),
                    target: format!("copy:{}", cb.text),
                    kind: "Clip",
                },
            ));
        }
    }
    if matches.is_empty() {
        let encoded = lumora_core::updater::url_encode_query(trimmed);
        matches.push((
            3,
            LauncherEntry {
                label: format!("Search Web: {trimmed}"),
                subtitle: "Open in default browser".to_string(),
                target: format!("https://www.google.com/search?q={encoded}"),
                kind: "Web",
            },
        ));
    }
    matches.sort_by_key(|(score, _)| *score);
    matches.into_iter().take(10).map(|(_, e)| e).collect()
}

pub fn execute_launcher_entry(entry: &LauncherEntry) {
    if let Some(copy_val) = entry.target.strip_prefix("copy:") {
        crate::desktop_tools::copy_text_to_clipboard(copy_val);
        crate::desktop_tools::push_lumora_toast("Copied Result", copy_val);
        return;
    }
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    storage::record_recent_launch(&entry.label, &entry.target, entry.kind, now_unix);

    let wide: Vec<u16> = OsStr::new(&entry.target)
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            None,
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
