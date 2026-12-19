//! Shared Liquid Glass optical refraction, specular rim sheen, and QR matrix rendering primitives.

use lumora_core::{RgbaColor, Settings, qr::QrMatrix, wallpapers};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, ID2D1RenderTarget,
};

#[inline]
pub fn d2d(c: RgbaColor, alpha_mul: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: (c.a * alpha_mul).clamp(0.0, 1.0),
    }
}

pub fn wallpaper_refraction_accent(settings: &Settings) -> RgbaColor {
    if let Some(w) = wallpapers::find_wallpaper(&settings.active_wallpaper_id) {
        return RgbaColor::from_hex(w.refraction_rim_hex, RgbaColor::new(0.22, 0.85, 1.0, 1.0));
    }
    RgbaColor::new(0.22, 0.85, 1.0, 1.0)
}

/// Renders a true Liquid Glass capsule/panel with:
/// - Deep frosted obsidian/acrylic base
/// - Wallpaper-aware optical edge refraction bleed
/// - 45-degree specular glass caustic reflection gradient
/// - Crisp optical top-bezel glass rim highlight + subtle outer border
pub unsafe fn draw_liquid_glass_panel(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    base_bg: RgbaColor,
    rim_accent: RgbaColor,
    border_col: RgbaColor,
    opacity: f32,
    refraction: f32,
) {
    let rr = D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    };

    // 1. Frosted obsidian / acrylic base
    if let Ok(bg_br) = rt.CreateSolidColorBrush(&d2d(base_bg, opacity.clamp(0.45, 0.98)), None) {
        rt.FillRoundedRectangle(&rr, &bg_br);
    }

    // 2. Optical wallpaper refraction radial bloom on top-left corner
    let refr = refraction.clamp(0.2, 2.0);
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    let r_stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: d2d(rim_accent, (0.14 * refr * opacity).min(0.32)),
        },
        D2D1_GRADIENT_STOP {
            position: 0.65,
            color: d2d(rim_accent, (0.04 * refr * opacity).min(0.12)),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
        },
    ];
    if let Ok(sc) = rt.CreateGradientStopCollection(&r_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
        let rprops = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F {
                x: rect.left + w * 0.22,
                y: rect.top + h * 0.14,
            },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: w * 0.68,
            radiusY: h * 0.85,
        };
        if let Ok(rbr) = rt.CreateRadialGradientBrush(&rprops, None, &sc) {
            rt.FillRoundedRectangle(&rr, &rbr);
        }
    }

    // 3. 45-degree Liquid Glass specular caustic sheen across panel
    let g_stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: D2D1_COLOR_F {
                r: 0.94,
                g: 0.98,
                b: 1.0,
                a: (0.15 * refr * opacity).min(0.28),
            },
        },
        D2D1_GRADIENT_STOP {
            position: 0.36,
            color: D2D1_COLOR_F {
                r: 0.94,
                g: 0.98,
                b: 1.0,
                a: (0.03 * refr * opacity).min(0.08),
            },
        },
        D2D1_GRADIENT_STOP {
            position: 0.72,
            color: D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: d2d(rim_accent, (0.09 * refr * opacity).min(0.20)),
        },
    ];
    if let Ok(sc) = rt.CreateGradientStopCollection(&g_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
        let lprops = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F { x: rect.left, y: rect.top },
            endPoint: D2D_POINT_2F { x: rect.right, y: rect.bottom },
        };
        if let Ok(lbr) = rt.CreateLinearGradientBrush(&lprops, None, &sc) {
            rt.FillRoundedRectangle(&rr, &lbr);
        }
    }

    // 4. Outer glass bezel stroke & inner ice specular rim
    if let Ok(b_br) = rt.CreateSolidColorBrush(&d2d(border_col, (0.78 * opacity).min(0.95)), None) {
        rt.DrawRoundedRectangle(&rr, &b_br, 1.15, None);
    }
    let inner = D2D_RECT_F {
        left: rect.left + 1.0,
        top: rect.top + 1.0,
        right: rect.right - 1.0,
        bottom: rect.bottom - 1.0,
    };
    if let Ok(rim_br) = rt.CreateSolidColorBrush(
        &D2D1_COLOR_F {
            r: 0.92,
            g: 0.97,
            b: 1.0,
            a: (0.24 * refr * opacity).min(0.45),
        },
        None,
    ) {
        rt.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: inner,
                radiusX: (radius - 1.0).max(2.0),
                radiusY: (radius - 1.0).max(2.0),
            },
            &rim_br,
            0.9,
            None,
        );
    }
}

/// Renders a QR code matrix cleanly onto Direct2D with white quiet-zone card.
pub unsafe fn draw_qr_matrix(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    matrix: &QrMatrix,
    rounded: bool,
) {
    let side = (rect.right - rect.left).min(rect.bottom - rect.top);
    let card = D2D_RECT_F {
        left: rect.left,
        top: rect.top,
        right: rect.left + side,
        bottom: rect.top + side,
    };
    if let Ok(wh) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.98 }, None) {
        rt.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: card, radiusX: 10.0, radiusY: 10.0 },
            &wh,
        );
    }
    let pad = 8.0;
    let cell = ((side - pad * 2.0) / matrix.size as f32).max(1.0);
    if let Ok(ink) = rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.02, g: 0.03, b: 0.06, a: 1.0 }, None) {
        for r in 0..matrix.size {
            for c in 0..matrix.size {
                if matrix.get(r, c) {
                    let x = card.left + pad + (c as f32) * cell;
                    let y = card.top + pad + (r as f32) * cell;
                    let m = D2D_RECT_F {
                        left: x,
                        top: y,
                        right: x + cell + 0.15,
                        bottom: y + cell + 0.15,
                    };
                    if rounded {
                        rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: m,
                                radiusX: cell * 0.3,
                                radiusY: cell * 0.3,
                            },
                            &ink,
                        );
                    } else {
                        rt.FillRectangle(&m, &ink);
                    }
                }
            }
        }
    }
}
