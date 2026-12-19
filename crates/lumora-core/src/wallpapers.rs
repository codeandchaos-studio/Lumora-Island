//! Built-in 4K wallpaper presets, glass refraction tint extraction, and Windows desktop wallpaper switching.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::brand::WALLPAPERS_DIR_NAME;
use crate::storage;

pub struct WallpaperAsset {
    pub id: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    pub tone: &'static str,
    pub refraction_bg_hex: &'static str,
    pub refraction_rim_hex: &'static str,
    pub bytes: &'static [u8],
}

pub const WALLPAPERS: &[WallpaperAsset] = &[
    WallpaperAsset {
        id: "aurora",
        name: "Northern Aurora",
        filename: "wall-aurora.jpg",
        tone: "Dark Obsidian",
        refraction_bg_hex: "#06111D",
        refraction_rim_hex: "#38D9FF",
        bytes: include_bytes!("../../../assets/wallpapers/wall-aurora.jpg"),
    },
    WallpaperAsset {
        id: "skyline",
        name: "Cobalt Skyline",
        filename: "wall-skyline.jpg",
        tone: "Midnight Blue",
        refraction_bg_hex: "#070C1B",
        refraction_rim_hex: "#60A5FA",
        bytes: include_bytes!("../../../assets/wallpapers/wall-skyline.jpg"),
    },
    WallpaperAsset {
        id: "peaks",
        name: "Alpine Peaks",
        filename: "wall-peaks.jpg",
        tone: "Slate Frost",
        refraction_bg_hex: "#0B1320",
        refraction_rim_hex: "#7DD3FC",
        bytes: include_bytes!("../../../assets/wallpapers/wall-peaks.jpg"),
    },
    WallpaperAsset {
        id: "emerald",
        name: "Emerald Mist",
        filename: "wall-emerald.jpg",
        tone: "Deep Jade",
        refraction_bg_hex: "#051412",
        refraction_rim_hex: "#34D399",
        bytes: include_bytes!("../../../assets/wallpapers/wall-emerald.jpg"),
    },
    WallpaperAsset {
        id: "dawn",
        name: "Porcelain Dawn",
        filename: "wall-dawn.jpg",
        tone: "Daylight Horizon",
        refraction_bg_hex: "#161B2A",
        refraction_rim_hex: "#BAE6FD",
        bytes: include_bytes!("../../../assets/wallpapers/wall-dawn.jpg"),
    },
    WallpaperAsset {
        id: "drift",
        name: "Liquid Drift",
        filename: "wall-drift.jpg",
        tone: "Sapphire Glass",
        refraction_bg_hex: "#081224",
        refraction_rim_hex: "#22D3EE",
        bytes: include_bytes!("../../../assets/wallpapers/wall-drift.jpg"),
    },
    WallpaperAsset {
        id: "meadow",
        name: "Velvet Meadow",
        filename: "wall-meadow.jpg",
        tone: "Forest Mist",
        refraction_bg_hex: "#0A1412",
        refraction_rim_hex: "#6EE7B7",
        bytes: include_bytes!("../../../assets/wallpapers/wall-meadow.jpg"),
    },
    WallpaperAsset {
        id: "summit",
        name: "Glacier Summit",
        filename: "wall-summit.jpg",
        tone: "Arctic Ice",
        refraction_bg_hex: "#0B1526",
        refraction_rim_hex: "#93C5FD",
        bytes: include_bytes!("../../../assets/wallpapers/wall-summit.jpg"),
    },
    WallpaperAsset {
        id: "sunset",
        name: "Amber Sunset",
        filename: "wall-sunset.jpg",
        tone: "Warm Horizon",
        refraction_bg_hex: "#1A1014",
        refraction_rim_hex: "#FBBF24",
        bytes: include_bytes!("../../../assets/wallpapers/wall-sunset.jpg"),
    },
    WallpaperAsset {
        id: "valley",
        name: "Twilight Valley",
        filename: "wall-valley.jpg",
        tone: "Indigo Dusk",
        refraction_bg_hex: "#0D0E20",
        refraction_rim_hex: "#A5B4FC",
        bytes: include_bytes!("../../../assets/wallpapers/wall-valley.jpg"),
    },
];

pub fn wallpapers_dir() -> PathBuf {
    storage::settings_dir().join(WALLPAPERS_DIR_NAME)
}

pub fn ensure_bundled_wallpapers() -> Vec<PathBuf> {
    let dir = wallpapers_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut paths = Vec::new();
    for w in WALLPAPERS {
        let p = dir.join(w.filename);
        if !p.exists() {
            let _ = std::fs::write(&p, w.bytes);
        }
        paths.push(p);
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let custom_dir = Path::new(&profile).join("Pictures").join("Wallpapers");
        if let Ok(rd) = std::fs::read_dir(custom_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp") {
                        paths.push(p);
                    }
                }
            }
        }
    }
    paths
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut std::ffi::c_void,
        f_win_ini: u32,
    ) -> i32;
}

pub fn apply_desktop_wallpaper(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    #[cfg(windows)]
    unsafe {
        let mut wide: Vec<u16> = OsStr::new(&path.to_string_lossy().as_ref())
            .encode_wide()
            .chain(Some(0))
            .collect();
        // SPI_SETDESKWALLPAPER = 0x0014, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE = 0x03
        SystemParametersInfoW(0x0014, 0, wide.as_mut_ptr().cast(), 0x03) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

pub fn find_wallpaper(id: &str) -> Option<&'static WallpaperAsset> {
    WALLPAPERS.iter().find(|w| w.id.eq_ignore_ascii_case(id))
}

pub fn active_windows_wallpaper_path() -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        let mut buf = [0u16; 520];
        // SPI_GETDESKWALLPAPER = 0x0073
        if SystemParametersInfoW(0x0073, buf.len() as u32, buf.as_mut_ptr().cast(), 0) != 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            if !s.is_empty() {
                let p = PathBuf::from(s);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn extract_wallpaper_accent_hex(wp_id: &str) -> (&'static str, &'static str) {
    if let Some(w) = find_wallpaper(wp_id) {
        (w.refraction_bg_hex, w.refraction_rim_hex)
    } else {
        ("#0C0D12", "#38D9FF")
    }
}
