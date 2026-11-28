use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(hex: &str, fallback: Self) -> Self {
        let trimmed = hex.trim().trim_start_matches('#');
        match trimmed.len() {
            6 => {
                if let Ok(v) = u32::from_str_radix(trimmed, 16) {
                    return Self {
                        r: ((v >> 16) & 0xFF) as f32 / 255.0,
                        g: ((v >> 8) & 0xFF) as f32 / 255.0,
                        b: (v & 0xFF) as f32 / 255.0,
                        a: 1.0,
                    };
                }
                fallback
            }
            8 => {
                if let Ok(v) = u32::from_str_radix(trimmed, 16) {
                    return Self {
                        r: ((v >> 24) & 0xFF) as f32 / 255.0,
                        g: ((v >> 16) & 0xFF) as f32 / 255.0,
                        b: ((v >> 8) & 0xFF) as f32 / 255.0,
                        a: (v & 0xFF) as f32 / 255.0,
                    };
                }
                fallback
            }
            _ => fallback,
        }
    }

    pub fn to_hex_rgb(self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        Self {
            a: alpha.clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let k = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * k,
            g: self.g + (other.g - self.g) * k,
            b: self.b + (other.b - self.b) * k,
            a: self.a + (other.a - self.a) * k,
        }
    }

    pub fn to_abgr_u32(self, alpha_override: Option<f32>) -> u32 {
        let a = (alpha_override.unwrap_or(self.a).clamp(0.0, 1.0) * 255.0).round() as u32;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u32;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u32;
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u32;
        (a << 24) | (b << 16) | (g << 8) | r
    }

    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
}
