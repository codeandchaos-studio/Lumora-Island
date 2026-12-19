//! Dedicated Direct2D drawers for Lumora Studio: Widget Library (12 categories),
//! 4K Wallpaper Gallery (10 bundled wallpapers), Desktop Profiles, Integrations & API Credentials, and Desktop Suite Hotkeys.

use lumora_core::credentials;
use lumora_core::wallpapers::WALLPAPERS;
use lumora_core::widgets::{DESKTOP_PROFILES, WIDGET_CATALOG, WidgetCategory};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};

use crate::{Action, ControlState, ControlUi, EditingField, HitBox, c};

pub unsafe fn draw_profiles_and_suite_overview(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    let pc_h = 166.0;
    let pc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + pc_h };
    ui.draw_card(pc, "One-Click Desktop Profiles & Pro Actions");

    let cols = 3usize;
    let gap = 10.0;
    let bw = (cw - 36.0 - gap * 2.0) / cols as f32;
    for (i, prof) in DESKTOP_PROFILES.iter().enumerate() {
        let r = i / cols;
        let col = i % cols;
        let x = cx + 18.0 + (col as f32) * (bw + gap);
        let ty = y + 42.0 + (r as f32) * 38.0;
        let rc = D2D_RECT_F { left: x, top: ty, right: x + bw, bottom: ty + 32.0 };
        let active = st.settings.active_profile.eq_ignore_ascii_case(prof.id);
        let hov = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::SelectProfile(i) });
        ui.draw_btn(rc, prof.name, active, hov);
    }

    let lp_rc = D2D_RECT_F { left: cx + 18.0, top: y + 124.0, right: cx + 220.0, bottom: y + 154.0 };
    let h_lp = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: lp_rc, action: Action::RunStudioTool(7) });
    ui.draw_btn(lp_rc, "Open Apps Launchpad", true, h_lp);

    let ly_rc = D2D_RECT_F { left: cx + 230.0, top: y + 124.0, right: cx + 432.0, bottom: y + 154.0 };
    let h_ly = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: ly_rc, action: Action::SaveWindowLayoutNow });
    ui.draw_btn(ly_rc, "Save Window Layout", false, h_ly);

    let wp_rc = D2D_RECT_F { left: cx + 442.0, top: y + 124.0, right: cx + cw - 18.0, bottom: y + 154.0 };
    let h_wp = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: wp_rc, action: Action::ShuffleWallpaper });
    ui.draw_btn(wp_rc, "Shuffle 4K Wallpaper", false, h_wp);

    y += pc_h + 16.0;
    y
}

pub unsafe fn draw_wallpaper_gallery_card(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    y: f32,
    cw: f32,
) -> f32 {
    let cols = 5usize;
    let rows = (WALLPAPERS.len() + cols - 1) / cols;
    let ch = 66.0 + (rows as f32) * 96.0;
    let wc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + ch };
    ui.draw_card(wc, "Built-In 4K Wallpaper Gallery & Liquid Refraction Source");

    let sh_rc = D2D_RECT_F { left: cx + cw - 178.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_sh = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: sh_rc, action: Action::ShuffleWallpaper });
    ui.draw_btn(sh_rc, "Shuffle Wallpaper", true, h_sh);

    let gap = 10.0;
    let tw = (cw - 36.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    for (idx, wp) in WALLPAPERS.iter().enumerate() {
        let r = idx / cols;
        let col = idx % cols;
        let x = cx + 18.0 + (col as f32) * (tw + gap);
        let ty = y + 52.0 + (r as f32) * 96.0;
        let rc = D2D_RECT_F { left: x, top: ty, right: x + tw, bottom: ty + 88.0 };
        let active = st.settings.active_wallpaper_id.eq_ignore_ascii_case(wp.id);
        st.hits.push(HitBox { rect: rc, action: Action::SelectWallpaper(idx) });

        if let (Ok(bg), Ok(bd)) = (
            ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.11 } else { 0.05 }), None),
            ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.72 } else { 0.12 }), None),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 12.0, radiusY: 12.0 };
            ui.rt.FillRoundedRectangle(&rr, &bg);
            ui.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.6 } else { 0.9 }, None);
        }
        if let Some((_, bmp)) = ui.wall_bmps.get(idx) {
            ui.rt.DrawBitmap(
                bmp,
                Some(&D2D_RECT_F { left: x + 4.0, top: ty + 4.0, right: x + tw - 4.0, bottom: ty + 62.0 }),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        if active {
            draw_check_badge(ui, x + tw - 12.0, ty + 12.0);
        }
        ui.draw_text(
            "Segoe UI Variable Text",
            wp.name,
            D2D_RECT_F { left: x + 4.0, top: ty + 64.0, right: x + tw - 4.0, bottom: ty + 86.0 },
            10.2,
            if active { 2 } else { 1 },
            1,
            c(0xF1F5F9, 1.0),
        );
    }

    y + ch + 16.0
}

pub unsafe fn draw_widgets_tab(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    // Category filter bar (0 = Featured, 1..=12 = 12 categories, 13 = All)
    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 148.0 };
    ui.draw_card(c1, &format!("Live Widget Library ({} Widgets · 12 Categories)", WIDGET_CATALOG.len()));

    let mut chips: Vec<(&str, usize)> = vec![("Featured", 0), ("All", 13)];
    for (ci, cat) in WidgetCategory::ALL.iter().enumerate() {
        chips.push((cat.label(), ci + 1));
    }
    let cols = 7usize;
    let gap = 7.0;
    let bw = (cw - 36.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    for (i, &(lbl, val)) in chips.iter().enumerate() {
        let r = i / cols;
        let col = i % cols;
        let x = cx + 18.0 + (col as f32) * (bw + gap);
        let ty = y + 44.0 + (r as f32) * 34.0;
        let rc = D2D_RECT_F { left: x, top: ty, right: x + bw, bottom: ty + 28.0 };
        let hov = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::SetWidgetCat(val) });
        ui.draw_btn(rc, lbl, st.widget_cat_filter == val, hov);
    }
    ui.draw_text(
        "Segoe UI Variable Text",
        "Click any widget card to pin/unpin it to the Glass Dock (Right Slot) or configure its API key below.",
        D2D_RECT_F { left: cx + 18.0, top: y + 114.0, right: cx + cw - 18.0, bottom: y + 138.0 },
        11.2,
        0,
        0,
        c(0x94A3B8, 1.0),
    );
    y += 164.0;

    let filtered: Vec<usize> = WIDGET_CATALOG
        .iter()
        .enumerate()
        .filter(|(_, w)| match st.widget_cat_filter {
            0 => w.featured,
            13 => true,
            k => WidgetCategory::ALL.get(k - 1).map(|c| *c == w.category).unwrap_or(true),
        })
        .map(|(i, _)| i)
        .collect();

    let w_cols = 3usize;
    let w_rows = (filtered.len() + w_cols - 1) / w_cols;
    let row_h = 94.0;
    let grid_h = 56.0 + (w_rows.max(1) as f32) * row_h;
    let cg = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + grid_h };
    ui.draw_card(cg, &format!("Showing {} Widget(s)", filtered.len()));

    let c_gap = 10.0;
    let card_w = (cw - 36.0 - c_gap * (w_cols as f32 - 1.0)) / w_cols as f32;
    for (pos, w_idx) in filtered.into_iter().enumerate() {
        let r = pos / w_cols;
        let col = pos % w_cols;
        let x = cx + 18.0 + (col as f32) * (card_w + c_gap);
        let ty = y + 44.0 + (r as f32) * row_h;
        let rc = D2D_RECT_F { left: x, top: ty, right: x + card_w, bottom: ty + 86.0 };
        let w = &WIDGET_CATALOG[w_idx];
        let pinned = st.settings.dock_left_widgets.iter().any(|x| x == w.id)
            || st.settings.dock_right_widgets.iter().any(|x| x == w.id);
        st.hits.push(HitBox { rect: rc, action: Action::ToggleDockWidget(w_idx) });
        if let (Ok(bg), Ok(bd)) = (
            ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if pinned { 0.13 } else { 0.05 }), None),
            ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if pinned { 0.48 } else { 0.12 }), None),
        ) {
            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 12.0, radiusY: 12.0 };
            ui.rt.FillRoundedRectangle(&rr, &bg);
            ui.rt.DrawRoundedRectangle(&rr, &bd, if pinned { 1.3 } else { 0.9 }, None);
        }
        if pinned {
            draw_check_badge(ui, x + card_w - 14.0, ty + 15.0);
        }
        let status = if pinned { "" } else { w.category.label() };
        ui.draw_text("Segoe UI Variable Text", w.name, D2D_RECT_F { left: x + 12.0, top: ty + 6.0, right: x + card_w - 78.0, bottom: ty + 34.0 }, 10.8, 2, 0, c(0xF8FAFC, 1.0));
        if !status.is_empty() {
            ui.draw_text("Consolas", status, D2D_RECT_F { left: x + card_w - 78.0, top: ty + 7.0, right: x + card_w - 10.0, bottom: ty + 28.0 }, 9.0, 1, 2, c(0x94A3B8, 0.85));
        }
        ui.draw_text("Segoe UI Variable Text", w.summary, D2D_RECT_F { left: x + 12.0, top: ty + 35.0, right: x + card_w - 10.0, bottom: ty + 81.0 }, 10.0, 0, 0, c(0xCBD5E1, 0.86));
    }
    y += grid_h + 16.0;

    // Live Feeds & Encrypted API Token Vault (Windows Credential Manager)
    let vc_h = 268.0;
    let vc = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + vc_h };
    ui.draw_card(vc, "Live Widget Feeds & Encrypted API Key Vault (Windows Credential Manager)");

    let gh_rc = D2D_RECT_F { left: cx + 18.0, top: y + 44.0, right: cx + cw * 0.49, bottom: y + 78.0 };
    st.hits.push(HitBox { rect: gh_rc, action: Action::FocusGithubInput });
    draw_box(ui, gh_rc, st.editing == EditingField::GithubUser, &st.github_draft, "GitHub username (e.g. octocat)");

    let wc_rc = D2D_RECT_F { left: cx + cw * 0.51, top: y + 44.0, right: cx + cw - 128.0, bottom: y + 78.0 };
    st.hits.push(HitBox { rect: wc_rc, action: Action::FocusWeatherCityInput });
    draw_box(ui, wc_rc, st.editing == EditingField::WeatherCity, &st.weather_draft, "Weather City (e.g. London)");

    let sv_rc = D2D_RECT_F { left: cx + cw - 118.0, top: y + 44.0, right: cx + cw - 18.0, bottom: y + 78.0 };
    let h_sv = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: sv_rc, action: Action::SaveFeedHandles });
    ui.draw_btn(sv_rc, "Save Feeds", true, h_sv);

    let tok_rc = D2D_RECT_F { left: cx + 18.0, top: y + 92.0, right: cx + cw - 150.0, bottom: y + 126.0 };
    st.hits.push(HitBox { rect: tok_rc, action: Action::FocusSecretTokenInput });
    draw_box(ui, tok_rc, st.editing == EditingField::SecretToken, &st.token_draft, "Paste read-only API token for selected connector below...");

    let st_rc = D2D_RECT_F { left: cx + cw - 140.0, top: y + 92.0, right: cx + cw - 18.0, bottom: y + 126.0 };
    let h_st = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: st_rc, action: Action::SaveSelectedToken });
    ui.draw_btn(st_rc, "Encrypt & Save", true, h_st);

    let svcs: &[(&str, &str)] = &[
        ("stripe", "Stripe"),
        ("shopify", "Shopify"),
        ("lemonsqueezy", "LemonSq"),
        ("paddle", "Paddle"),
        ("gumroad", "Gumroad"),
        ("polar", "Polar"),
        ("dodo", "Dodo"),
        ("supabase", "Supabase"),
        ("linear", "Linear"),
        ("deepseek", "DeepSeek"),
        ("plausible", "Plausible"),
        ("youtube", "YouTube"),
    ];
    let s_cols = 6usize;
    let sw = (cw - 36.0 - 30.0) / s_cols as f32;
    for (i, &(sid, lbl)) in svcs.iter().enumerate() {
        let r = i / s_cols;
        let col = i % s_cols;
        let x = cx + 18.0 + (col as f32) * (sw + 6.0);
        let ty = y + 142.0 + (r as f32) * 34.0;
        let rc = D2D_RECT_F { left: x, top: ty, right: x + sw, bottom: ty + 28.0 };
        let sel = st.selected_secret_svc == i;
        let saved = credentials::has_secret(sid);
        let tag = if saved { format!("{lbl} *") } else { lbl.to_string() };
        let hov = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::SelectSecretService(i) });
        ui.draw_btn(rc, &tag, sel, hov);
    }
    ui.draw_text(
        "Segoe UI Variable Text",
        "(*) Stored encrypted in Windows Credential Manager (never plaintext JSON).",
        D2D_RECT_F { left: cx + 18.0, top: y + 224.0, right: cx + cw - 18.0, bottom: y + 252.0 },
        11.2,
        0,
        0,
        c(0x7DD3FC, 0.95),
    );

    y + vc_h + 16.0
}

unsafe fn draw_check_badge(ui: &ControlUi, cx: f32, cy: f32) {
    if let (Ok(wh), Ok(ink)) = (
        ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.96), None),
        ui.rt.CreateSolidColorBrush(&c(0x0B0F17, 1.0), None),
    ) {
        ui.rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: 7.5,
                radiusY: 7.5,
            },
            &wh,
        );
        ui.rt.DrawLine(D2D_POINT_2F { x: cx - 3.2, y: cy + 0.2 }, D2D_POINT_2F { x: cx - 0.8, y: cy + 2.7 }, &ink, 1.7, None);
        ui.rt.DrawLine(D2D_POINT_2F { x: cx - 0.8, y: cy + 2.7 }, D2D_POINT_2F { x: cx + 3.6, y: cy - 2.3 }, &ink, 1.7, None);
    }
}

unsafe fn draw_box(ui: &ControlUi, rect: D2D_RECT_F, active: bool, draft: &str, placeholder: &str) {
    if let (Ok(bg), Ok(bd)) = (
        ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.09 } else { 0.05 }), None),
        ui.rt.CreateSolidColorBrush(&c(if active { 0x38BDF8 } else { 0xFFFFFF }, if active { 0.82 } else { 0.14 }), None),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect, radiusX: 10.0, radiusY: 10.0 };
        ui.rt.FillRoundedRectangle(&rr, &bg);
        ui.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.3 } else { 0.9 }, None);
    }
    let lbl = if draft.is_empty() && !active {
        placeholder.to_string()
    } else if active {
        format!("{draft}|")
    } else {
        draft.to_string()
    };
    let col = if draft.is_empty() && !active { c(0x94A3B8, 0.85) } else { c(0xF8FAFC, 1.0) };
    ui.draw_text("Segoe UI Variable Text", &lbl, D2D_RECT_F { left: rect.left + 10.0, right: rect.right - 10.0, ..rect }, 11.5, 0, 0, col);
}
