pub mod brand;
pub mod color;
pub mod ipc;
pub mod settings;
pub mod storage;
pub mod themes;

pub use brand::*;
pub use color::RgbaColor;
pub use settings::*;
pub use themes::{ThemePalette, THEME_PALETTES, find_theme};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_is_lumora_obsidian() {
        let s = Settings::default();
        assert_eq!(s.theme_preset, "lumora-obsidian");
        assert_eq!(s.shape_style, ShapeStyle::Notch);
    }

    #[test]
    fn bottom_anchor_converts_notch_to_pill() {
        let mut s = Settings::default();
        s.position = Position::BottomCenter;
        s.shape_style = ShapeStyle::Notch;
        let clean = s.sanitized();
        assert_eq!(clean.shape_style, ShapeStyle::Pill);
    }

    #[test]
    fn hex_parsing_and_theme_switching() {
        let mut s = Settings::default();
        s.apply_theme_preset("slate");
        assert_eq!(s.theme_preset, "slate");
        let resolved = s.resolved_colors();
        assert_eq!(resolved.bg.to_hex_rgb(), "#101724");
    }
}
