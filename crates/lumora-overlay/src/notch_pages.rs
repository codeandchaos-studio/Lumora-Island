//! Multi-page macOS Liquid Glass Dynamic Notch pages + Lumora Companion Face + Privacy Dots + Deck controls.

use lumora_core::{LumoraUserData, ProgressStyle, RgbaColor, Settings, qr, storage};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};

use crate::desktop_tools;
use crate::glass;
use crate::renderer::{HitAction, HitTarget, IslandRenderer};
use crate::state::SharedState;

pub fn page_label(id: &str) -> &'static str {
    match id {
        "home" | "overview" => "Home",
        "music" => "Music",
        "focus" => "Pomodoro",
        "water" => "Water Drink",
        "shelf" => "Shelf",
        "clipboard" => "Clipboard",
        "transfer" => "Transfer",
        "tasks" => "List Tasks",
        "calendar" => "Calendar",
        "weather" => "Weather",
        "prayer" => "Worship",
        "finance" => "Finance",
        "control" | "system" | "tools" => "Control",
        _ => "Home",
    }
}

pub unsafe fn draw_glass_pill_btn(
    r: &mut IslandRenderer,
    rc: D2D_RECT_F,
    label: &str,
    action: HitAction,
    active: bool,
    fill_override: Option<RgbaColor>,
    fg: RgbaColor,
    opacity: f32,
) {
    r.hit_targets.push(HitTarget { rect: rc, action });
    let is_dark_surface = fg.r > 0.5;
    let bg_col = if let Some(ov) = fill_override {
        ov
    } else if active {
        if is_dark_surface {
            RgbaColor::new(0.97, 0.98, 1.0, 0.95)
        } else {
            RgbaColor::new(0.08, 0.10, 0.15, 0.92)
        }
    } else {
        RgbaColor::new(fg.r, fg.g, fg.b, 0.10)
    };
    let bd_col = RgbaColor::new(fg.r, fg.g, fg.b, if active { 0.30 } else { 0.15 });
    let txt_col = if fill_override.is_some() {
        RgbaColor::new(1.0, 1.0, 1.0, 1.0)
    } else if active {
        if is_dark_surface {
            RgbaColor::new(0.06, 0.08, 0.12, 1.0)
        } else {
            RgbaColor::new(0.98, 0.99, 1.0, 1.0)
        }
    } else {
        fg
    };
    let rad = ((rc.bottom - rc.top) * 0.48).min(13.0);
    if let (Ok(bg), Ok(bd), Ok(fmt), Ok(tbr)) = (
        r.brush(bg_col, opacity),
        r.brush(bd_col, opacity),
        r.text_format(&"Segoe UI Variable Display", 10.6, true, 1),
        r.brush(txt_col, opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: rad, radiusY: rad };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 0.85, None);
        r.draw_text(label, rc, &fmt, &tbr);
    }
}

unsafe fn draw_glass_card(r: &IslandRenderer, rc: D2D_RECT_F, fg: RgbaColor, opacity: f32, radius: f32) {
    if let (Ok(bg), Ok(bd)) = (
        r.brush(fg, 0.065 * opacity),
        r.brush(fg, 0.13 * opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: radius, radiusY: radius };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 0.85, None);
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_home_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    // Sub-header chips inside Home: [ Daily | Work ] + Sparkle Command + Quick Log
    let work_mode = settings.home_work_mode;
    let cw = (body.right - body.left - 30.0) / 4.0;
    let art_s = 46.0;

    // Card 1: Music + Daily/Work Segmented Pill
    let c1 = D2D_RECT_F { left: body.left, top: body.top, right: body.left + cw * 1.18, bottom: body.bottom };
    draw_glass_card(r, c1, fg, opacity, 14.0);
    let art_rc = D2D_RECT_F { left: c1.left + 10.0, top: c1.top + 10.0, right: c1.left + 10.0 + art_s, bottom: c1.top + 10.0 + art_s };
    if let Some(ref bmp) = r.cached_art_bitmap {
        r.render_target.DrawBitmap(bmp, Some(&art_rc), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
    } else if let Ok(ab) = r.brush(accent, 0.35 * opacity) {
        r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: art_rc, radiusX: 10.0, radiusY: 10.0 }, &ab);
    }
    let m_title = if state.media.title.is_empty() { "No Media Playing" } else { &state.media.title };
    let m_art = if state.media.artist.is_empty() { &settings.display_name } else { &state.media.artist };
    if let (Ok(tf), Ok(sf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.2, true, 0),
        r.text_format(&settings.font_family, 9.8, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text(m_title, D2D_RECT_F { left: art_rc.right + 8.0, top: c1.top + 10.0, right: c1.right - 8.0, bottom: c1.top + 26.0 }, &tf, &fgb);
        r.draw_text(m_art, D2D_RECT_F { left: art_rc.right + 8.0, top: c1.top + 26.0, right: c1.right - 8.0, bottom: c1.top + 40.0 }, &sf, &secb);
    }
    let bw = (c1.right - c1.left - 24.0) / 3.0;
    for (idx, (lbl, act)) in [
        ("<<", HitAction::MediaPrev),
        (if state.media.is_playing { "||" } else { ">" }, HitAction::MediaTogglePlay),
        (">>", HitAction::MediaNext),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = c1.left + 8.0 + (idx as f32) * (bw + 4.0);
        draw_glass_pill_btn(
            r,
            D2D_RECT_F { left: bx, top: c1.top + 66.0, right: bx + bw, bottom: c1.top + 90.0 },
            lbl,
            act,
            idx == 1 && state.media.is_playing,
            None,
            fg,
            opacity,
        );
    }
    // Daily | Work Segmented Pill at bottom of Card 1
    let seg_w = (c1.right - c1.left - 20.0) * 0.5;
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: c1.left + 8.0, top: c1.bottom - 32.0, right: c1.left + 8.0 + seg_w, bottom: c1.bottom - 8.0 },
        "Daily",
        HitAction::ToggleHomeWorkMode,
        !work_mode,
        if !work_mode { Some(RgbaColor::new(0.15, 0.45, 0.92, 0.95)) } else { None },
        fg,
        opacity,
    );
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: c1.left + 12.0 + seg_w, top: c1.bottom - 32.0, right: c1.right - 8.0, bottom: c1.bottom - 8.0 },
        "Work",
        HitAction::ToggleHomeWorkMode,
        work_mode,
        if work_mode { Some(RgbaColor::new(0.15, 0.45, 0.92, 0.95)) } else { None },
        fg,
        opacity,
    );

    // Card 2: 5-day Calendar Strip & Agenda
    let c2 = D2D_RECT_F { left: c1.right + 10.0, top: body.top, right: c1.right + 10.0 + cw * 1.18, bottom: body.bottom };
    draw_glass_card(r, c2, fg, opacity, 14.0);
    let now_tm = crate::renderer::local_system_time_pub();
    let d_base = now_tm.wDay as i32;
    let mut c_left = c2.left + 10.0;
    let step_x = (c2.right - c2.left - 20.0) / 5.0;
    for d in -2..=2i32 {
        let day_n = (d_base + d).clamp(1, 31);
        let d_rc = D2D_RECT_F { left: c_left, top: c2.top + 10.0, right: c_left + step_x, bottom: c2.top + 36.0 };
        if d == 0 {
            if let Ok(br) = r.brush(RgbaColor::new(0.22, 0.56, 0.98, 0.92), opacity) {
                r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d_rc, radiusX: 7.0, radiusY: 7.0 }, &br);
            }
        }
        if let (Ok(df), Ok(db)) = (
            r.text_format(&settings.font_family, 11.5, d == 0, 1),
            r.brush(if d == 0 { RgbaColor::new(1.0, 1.0, 1.0, 1.0) } else { fg }, opacity),
        ) {
            r.draw_text(&day_n.to_string(), d_rc, &df, &db);
        }
        c_left += step_x;
    }
    let agenda = user_data
        .calendar_events
        .first()
        .map(|ev| format!("{} · {}", ev.time_label, ev.summary))
        .unwrap_or_else(|| "No agenda today".to_string());
    if let (Ok(sf), Ok(secb), Ok(fgb)) = (
        r.text_format(&settings.font_family, 10.4, false, 0),
        r.brush(sec, opacity),
        r.brush(fg, opacity),
    ) {
        r.draw_text(&agenda, D2D_RECT_F { left: c2.left + 10.0, top: c2.top + 48.0, right: c2.right - 10.0, bottom: c2.top + 88.0 }, &sf, &fgb);
        r.draw_text(&format!("Ask / Command  ({} notes)", user_data.notes.len()), D2D_RECT_F { left: c2.left + 10.0, top: c2.bottom - 30.0, right: c2.right - 10.0, bottom: c2.bottom - 8.0 }, &sf, &secb);
    }

    if work_mode {
        // Work Mode: Wide Interactive Tasks Card instead of Weather & Water
        let c3 = D2D_RECT_F { left: c2.right + 10.0, top: body.top, right: body.right, bottom: body.bottom };
        draw_glass_card(r, c3, fg, opacity, 14.0);
        let done_cnt = user_data.notes.iter().filter(|n| n.done).count();
        if let (Ok(hf), Ok(nf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 11.2, true, 0),
            r.text_format(&settings.font_family, 10.6, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text(&format!("Work Tasks ({done_cnt}/{})", user_data.notes.len()), D2D_RECT_F { left: c3.left + 12.0, top: c3.top + 10.0, right: c3.right - 12.0, bottom: c3.top + 28.0 }, &hf, &fgb);
            for (i, n) in user_data.notes.iter().take(4).enumerate() {
                let ny = c3.top + 34.0 + (i as f32) * 23.0;
                let nrc = D2D_RECT_F { left: c3.left + 12.0, top: ny, right: c3.right - 12.0, bottom: ny + 21.0 };
                r.hit_targets.push(HitTarget { rect: nrc, action: HitAction::ToggleNote(n.id) });
                let mark = if n.done { "[x]" } else { "[ ]" };
                r.draw_text(&format!("{mark}  {}", n.text), nrc, &nf, if n.done { &secb } else { &fgb });
            }
            if user_data.notes.is_empty() {
                r.draw_text("Add tasks in Control Center", D2D_RECT_F { left: c3.left + 12.0, top: c3.top + 46.0, right: c3.right - 12.0, bottom: c3.top + 70.0 }, &nf, &secb);
            }
        }
    } else {
        // Daily Mode: Card 3 Weather + Card 4 Water Ring
        let live = storage::load_live_widgets_snapshot();
        let rem_w = body.right - (c2.right + 10.0);
        let w_card_w = (rem_w - 10.0) * 0.45;
        let c3 = D2D_RECT_F { left: c2.right + 10.0, top: body.top, right: c2.right + 10.0 + w_card_w, bottom: body.bottom };
        draw_glass_card(r, c3, fg, opacity, 14.0);
        let sun_cx = c3.left + 26.0;
        let sun_cy = c3.top + 44.0;
        if let Ok(sun_br) = r.brush(RgbaColor::new(0.98, 0.78, 0.16, 1.0), opacity) {
            r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: sun_cx, y: sun_cy }, radiusX: 11.0, radiusY: 11.0 }, &sun_br);
        }
        let has_weather = !live.weather_city.trim().is_empty();
        let deg_txt = if has_weather { format!("{:.0}°", live.weather_temp_c) } else { "--°".to_string() };
        let cond_txt = if has_weather { live.weather_cond.as_str() } else { "No city set" };
        let city_txt = if has_weather { live.weather_city.as_str() } else { "Set in Controls" };
        if let (Ok(hf), Ok(tf), Ok(sf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 10.0, false, 0),
            r.text_format(&settings.font_family, 21.0, true, 0),
            r.text_format(&settings.font_family, 10.0, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text("Weather", D2D_RECT_F { left: c3.left + 10.0, top: c3.top + 8.0, right: c3.right - 10.0, bottom: c3.top + 22.0 }, &hf, &secb);
            r.draw_text(&deg_txt, D2D_RECT_F { left: sun_cx + 16.0, top: c3.top + 30.0, right: c3.right - 6.0, bottom: c3.top + 58.0 }, &tf, &fgb);
            r.draw_text(cond_txt, D2D_RECT_F { left: c3.left + 10.0, top: c3.top + 74.0, right: c3.right - 10.0, bottom: c3.top + 92.0 }, &sf, &fgb);
            r.draw_text(city_txt, D2D_RECT_F { left: c3.left + 10.0, top: c3.top + 92.0, right: c3.right - 10.0, bottom: c3.bottom - 10.0 }, &sf, &secb);
        }

        let c4 = D2D_RECT_F { left: c3.right + 10.0, top: body.top, right: body.right, bottom: body.bottom };
        draw_glass_card(r, c4, fg, opacity, 14.0);
        let pct = ((user_data.water_log.ml as f32 / user_data.water_log.goal_ml.max(200) as f32) * 100.0).clamp(0.0, 100.0);
        let wcx = c4.left + 32.0;
        let wcy = c4.top + 50.0;
        if let (Ok(bg_r), Ok(f_r)) = (
            r.brush(RgbaColor::new(0.22, 0.56, 0.98, 0.22), opacity),
            r.brush(RgbaColor::new(0.22, 0.62, 0.98, 0.95), opacity),
        ) {
            r.render_target.DrawEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: wcx, y: wcy }, radiusX: 18.0, radiusY: 18.0 }, &bg_r, 3.5, None);
            let segs = ((pct / 100.0) * 16.0).round() as usize;
            let mut prev = D2D_POINT_2F { x: wcx, y: wcy - 18.0 };
            for i in 1..=segs {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0) * std::f32::consts::TAU;
                let np = D2D_POINT_2F { x: wcx + ang.cos() * 18.0, y: wcy + ang.sin() * 18.0 };
                r.render_target.DrawLine(prev, np, &f_r, 3.6, None);
                prev = np;
            }
        }
        if let (Ok(pf), Ok(sf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 10.2, true, 1),
            r.text_format(&settings.font_family, 9.8, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text(&format!("{:.0}%", pct), D2D_RECT_F { left: wcx - 16.0, top: wcy - 8.0, right: wcx + 16.0, bottom: wcy + 8.0 }, &pf, &fgb);
            r.draw_text("Water", D2D_RECT_F { left: c4.left + 10.0, top: c4.top + 8.0, right: c4.right - 10.0, bottom: c4.top + 22.0 }, &sf, &secb);
            r.draw_text(&format!("{} ml", user_data.water_log.ml), D2D_RECT_F { left: wcx + 24.0, top: c4.top + 38.0, right: c4.right - 8.0, bottom: c4.top + 54.0 }, &pf, &fgb);
        }
        draw_glass_pill_btn(
            r,
            D2D_RECT_F { left: c4.left + 12.0, top: c4.bottom - 32.0, right: c4.right - 12.0, bottom: c4.bottom - 8.0 },
            "+200 ml",
            HitAction::AddWaterMl(200),
            false,
            Some(RgbaColor::new(0.14, 0.44, 0.85, 0.92)),
            fg,
            opacity,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_music_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
    time_sec: f64,
) {
    let cassette = settings.retro_cassette_mode;
    if cassette {
        // Retro Cassette warm album-tinted wash
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: accent.r * 0.45, g: accent.g * 0.35, b: accent.b * 0.25, a: 0.42 * opacity } },
            D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: accent.r * 0.22, g: accent.g * 0.14, b: accent.b * 0.10, a: 0.08 * opacity } },
        ];
        if let Ok(sc) = r.render_target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: body.left, y: body.top },
                endPoint: D2D_POINT_2F { x: body.right, y: body.bottom },
            };
            if let Ok(lbr) = r.render_target.CreateLinearGradientBrush(&lp, None, &sc) {
                r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: body, radiusX: 14.0, radiusY: 14.0 }, &lbr);
            }
        }
        // Cassette Shell on Left
        let deck = D2D_RECT_F { left: body.left + 8.0, top: body.top + 4.0, right: body.left + 196.0, bottom: body.top + 102.0 };
        if let (Ok(sh), Ok(lbl), Ok(reel), Ok(ink)) = (
            r.brush(RgbaColor::new(0.08, 0.08, 0.10, 0.94), opacity),
            r.brush(accent, 0.88 * opacity),
            r.brush(RgbaColor::new(0.96, 0.96, 0.96, 0.95), opacity),
            r.brush(RgbaColor::new(0.05, 0.06, 0.09, 1.0), opacity),
        ) {
            r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: deck, radiusX: 10.0, radiusY: 10.0 }, &sh);
            let strip = D2D_RECT_F { left: deck.left + 12.0, top: deck.top + 8.0, right: deck.right - 12.0, bottom: deck.top + 32.0 };
            r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: strip, radiusX: 5.0, radiusY: 5.0 }, &lbl);
            let mtitle = if state.media.title.is_empty() { "Lumora Tape" } else { &state.media.title };
            if let Ok(tf) = r.text_format(&settings.font_family, 10.2, true, 0) {
                r.draw_text(mtitle, D2D_RECT_F { left: strip.left + 6.0, right: strip.right - 6.0, ..strip }, &tf, &ink);
            }
            let rot = if state.media.is_playing { time_sec as f32 * 2.2 } else { 0.0 };
            for rx in [deck.left + 54.0, deck.right - 54.0] {
                let ry = deck.top + 60.0;
                r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: ry }, radiusX: 13.0, radiusY: 13.0 }, &reel);
                r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: rx, y: ry }, radiusX: 5.0, radiusY: 5.0 }, &sh);
                for sp in 0..4 {
                    let ang = rot + (sp as f32) * std::f32::consts::FRAC_PI_2;
                    r.render_target.DrawLine(
                        D2D_POINT_2F { x: rx + ang.cos() * 5.0, y: ry + ang.sin() * 5.0 },
                        D2D_POINT_2F { x: rx + ang.cos() * 11.0, y: ry + ang.sin() * 11.0 },
                        &sh,
                        1.8,
                        None,
                    );
                }
            }
        }
        // Chunky Transport Below Cassette
        for (i, (lbl, act)) in [
            ("<<", HitAction::MediaPrev),
            (if state.media.is_playing { "||" } else { ">" }, HitAction::MediaTogglePlay),
            (">>", HitAction::MediaNext),
            ("Deck", HitAction::ToggleRetroCassette),
        ]
        .into_iter()
        .enumerate()
        {
            let bx = body.left + 8.0 + (i as f32) * 48.0;
            draw_glass_pill_btn(
                r,
                D2D_RECT_F { left: bx, top: body.top + 110.0, right: bx + 44.0, bottom: body.top + 138.0 },
                lbl,
                act,
                i == 1,
                if i == 1 { Some(accent) } else { None },
                fg,
                opacity,
            );
        }
        // Synced Lyrics & Tick Bar on Right
        let lx = body.left + 212.0;
        let l_line = if state.active_lyric.is_empty() { "Synced lyrics ready when audio plays" } else { &state.active_lyric };
        let l_next = if state.next_lyric.is_empty() { "Toggle Vinyl / Cassette anytime" } else { &state.next_lyric };
        if let (Ok(lf), Ok(sf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 14.5, true, 0),
            r.text_format(&settings.font_family, 11.2, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text(l_line, D2D_RECT_F { left: lx, top: body.top + 24.0, right: body.right - 8.0, bottom: body.top + 66.0 }, &lf, &fgb);
            r.draw_text(l_next, D2D_RECT_F { left: lx, top: body.top + 68.0, right: body.right - 8.0, bottom: body.top + 96.0 }, &sf, &secb);
        }
        let ticks = 28usize;
        let ratio = if state.media.duration_sec > 0.5 { (state.media.position_sec / state.media.duration_sec).clamp(0.0, 1.0) as f32 } else { 0.45 };
        let filled = (ratio * ticks as f32).round() as usize;
        let tw = ((body.right - 12.0 - lx) / ticks as f32).max(4.0);
        if let (Ok(fbr), Ok(ebr)) = (r.brush(accent, 0.95 * opacity), r.brush(fg, 0.16 * opacity)) {
            for t in 0..ticks {
                let tx = lx + (t as f32) * tw;
                r.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: tx, top: body.top + 114.0, right: tx + tw - 2.5, bottom: body.top + 126.0 }, radiusX: 2.0, radiusY: 2.0 },
                    if t < filled { &fbr } else { &ebr },
                );
            }
        }
        return;
    }

    // Standard Spinning Vinyl Disc + Wavy Scrubber View
    let vcx = body.left + 64.0;
    let vcy = body.top + 66.0;
    let vr = 52.0;
    if let (Ok(disc_br), Ok(grv_br), Ok(spindle)) = (
        r.brush(RgbaColor::new(0.06, 0.06, 0.08, 0.96), opacity),
        r.brush(RgbaColor::new(1.0, 1.0, 1.0, 0.11), opacity),
        r.brush(accent, 0.85 * opacity),
    ) {
        r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: vr, radiusY: vr }, &disc_br);
        for rad in [45.0, 38.0, 31.0] {
            r.render_target.DrawEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: rad, radiusY: rad }, &grv_br, 0.8, None);
        }
        let art_rc = D2D_RECT_F { left: vcx - 21.0, top: vcy - 21.0, right: vcx + 21.0, bottom: vcy + 21.0 };
        if let Some(ref bmp) = r.cached_art_bitmap {
            r.render_target.DrawBitmap(bmp, Some(&art_rc), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        } else {
            r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: vcx, y: vcy }, radiusX: 19.0, radiusY: 19.0 }, &spindle);
        }
    }

    let rx = body.left + 134.0;
    let title = if state.media.title.is_empty() { "No Active Track" } else { &state.media.title };
    let artist = if state.media.artist.is_empty() { "Play audio on Spotify or browser" } else { &state.media.artist };
    if let (Ok(tf), Ok(af), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 15.0, true, 0),
        r.text_format(&settings.font_family, 11.5, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text(title, D2D_RECT_F { left: rx, top: body.top + 8.0, right: body.right - 84.0, bottom: body.top + 32.0 }, &tf, &fgb);
        r.draw_text(artist, D2D_RECT_F { left: rx, top: body.top + 32.0, right: body.right - 84.0, bottom: body.top + 50.0 }, &af, &secb);
    }
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: body.right - 78.0, top: body.top + 10.0, right: body.right - 4.0, bottom: body.top + 34.0 },
        "Cassette",
        HitAction::ToggleRetroCassette,
        false,
        None,
        fg,
        opacity,
    );

    let scrub_rc = D2D_RECT_F { left: rx + 36.0, top: body.top + 60.0, right: body.right - 44.0, bottom: body.top + 78.0 };
    r.last_scrubber_rect = Some(scrub_rc);
    r.hit_targets.push(HitTarget { rect: scrub_rc, action: HitAction::MediaScrub });
    let ratio = if state.media.duration_sec > 0.5 { (state.media.position_sec / state.media.duration_sec).clamp(0.0, 1.0) as f32 } else { 0.35 };
    r.draw_progress_bar(scrub_rc, ratio, ProgressStyle::Wavy, accent, sec, opacity, time_sec);
    let pos_s = format!("{}:{:02}", state.media.position_sec as u32 / 60, state.media.position_sec as u32 % 60);
    let rem_s = if state.media.duration_sec > state.media.position_sec {
        let d = (state.media.duration_sec - state.media.position_sec) as u32;
        format!("-{}:{:02}", d / 60, d % 60)
    } else {
        "-0:00".to_string()
    };
    if let (Ok(tmf), Ok(secb)) = (r.text_format("Consolas", 10.0, false, 0), r.brush(sec, opacity)) {
        r.draw_text(&pos_s, D2D_RECT_F { left: rx, top: body.top + 59.0, right: rx + 34.0, bottom: body.top + 79.0 }, &tmf, &secb);
        r.draw_text(&rem_s, D2D_RECT_F { left: body.right - 40.0, top: body.top + 59.0, right: body.right, bottom: body.top + 79.0 }, &tmf, &secb);
    }

    let cy = body.top + 96.0;
    for (i, (lbl, act)) in [
        ("<<", HitAction::MediaPrev),
        (if state.media.is_playing { "||" } else { ">" }, HitAction::MediaTogglePlay),
        (">>", HitAction::MediaNext),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = rx + 64.0 + (i as f32) * 52.0;
        draw_glass_pill_btn(r, D2D_RECT_F { left: bx, top: cy, right: bx + 44.0, bottom: cy + 32.0 }, lbl, act, i == 1 && state.media.is_playing, None, fg, opacity);
    }
    draw_glass_pill_btn(r, D2D_RECT_F { left: body.right - 76.0, top: cy + 3.0, right: body.right - 42.0, bottom: cy + 29.0 }, "V-", HitAction::MediaVolDelta(-0.08), false, None, fg, opacity);
    draw_glass_pill_btn(r, D2D_RECT_F { left: body.right - 38.0, top: cy + 3.0, right: body.right - 4.0, bottom: cy + 29.0 }, "V+", HitAction::MediaVolDelta(0.08), false, None, fg, opacity);
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_focus_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let amber = RgbaColor::new(0.96, 0.62, 0.08, 1.0);
    // Top mode tabs: Timer | Pomodoro | Stopwatch + Start CTA
    for (idx, lbl) in ["Timer", "Pomodoro", "Stopwatch"].iter().enumerate() {
        let bx = body.left + (idx as f32) * 86.0;
        draw_glass_pill_btn(
            r,
            D2D_RECT_F { left: bx, top: body.top, right: bx + 80.0, bottom: body.top + 26.0 },
            lbl,
            HitAction::SetFocusMode(idx as u8),
            state.focus_mode == idx as u8,
            None,
            fg,
            opacity,
        );
    }

    let is_sw = state.focus_mode == 2;
    let action_lbl = if is_sw {
        if state.stopwatch_running { "Pause" } else { "Start" }
    } else if state.timer.running {
        if state.timer.paused { "Resume" } else { "Pause" }
    } else {
        "Start"
    };
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: body.right - 134.0, top: body.top, right: body.right - 52.0, bottom: body.top + 26.0 },
        action_lbl,
        if is_sw { HitAction::StopwatchToggle } else if state.timer.running { HitAction::TimerTogglePause } else { HitAction::TimerPreset(state.focus_blocks_mins * 60) },
        true,
        Some(amber),
        fg,
        opacity,
    );
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: body.right - 48.0, top: body.top, right: body.right, bottom: body.top + 26.0 },
        "Reset",
        if is_sw { HitAction::StopwatchReset } else { HitAction::TimerStop },
        false,
        None,
        fg,
        opacity,
    );

    // 12 Clickable Amber Block Duration Bars (5..60m) on left, Big Countdown on right
    let active_blocks = (state.focus_blocks_mins / 5).clamp(1, 12);
    let block_w = 24.0;
    let block_gap = 5.0;
    for b in 0..12usize {
        let bx = body.left + (b as f32) * (block_w + block_gap);
        let brc = D2D_RECT_F { left: bx, top: body.top + 48.0, right: bx + block_w, bottom: body.top + 96.0 };
        r.hit_targets.push(HitTarget { rect: brc, action: HitAction::SetFocusMinutes(((b + 1) * 5) as u32) });
        let lit = (b + 1) as u32 <= active_blocks;
        if let Ok(br) = r.brush(amber, if lit { 0.94 * opacity } else { 0.24 * opacity }) {
            r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: brc, radiusX: 6.0, radiusY: 6.0 }, &br);
        }
        if matches!(b + 1, 3 | 6 | 9 | 12) {
            if let (Ok(mf), Ok(sbr)) = (r.text_format("Consolas", 9.8, true, 1), r.brush(sec, opacity)) {
                r.draw_text(&((b + 1) * 5).to_string(), D2D_RECT_F { left: bx - 4.0, top: body.top + 33.0, right: bx + block_w + 4.0, bottom: body.top + 46.0 }, &mf, &sbr);
            }
        }
    }

    let rem_sec = if is_sw {
        state.stopwatch_sec as u32
    } else if state.timer.running {
        state.timer.remaining_sec.ceil() as u32
    } else {
        state.focus_blocks_mins * 60
    };
    let read = format!("{:02}:{:02}", rem_sec / 60, rem_sec % 60);
    if let (Ok(tf), Ok(sf), Ok(abr), Ok(sbr)) = (
        r.text_format(&settings.font_family, 31.0, true, 1),
        r.text_format(&settings.font_family, 10.5, false, 1),
        r.brush(amber, opacity),
        r.brush(sec, opacity),
    ) {
        let rx = body.left + 356.0;
        r.draw_text(&read, D2D_RECT_F { left: rx, top: body.top + 40.0, right: body.right, bottom: body.top + 82.0 }, &tf, &abr);
        let sub = match state.focus_mode {
            0 => "Timer",
            2 => "Stopwatch",
            _ => "Focus",
        };
        r.draw_text(sub, D2D_RECT_F { left: rx, top: body.top + 82.0, right: body.right, bottom: body.top + 98.0 }, &sf, &sbr);
    }

    // Bottom 4 metrics strip
    let stats = [
        ("Short break", format!("{} min", settings.pomodoro_break_mins)),
        ("Long break", "15 min".to_string()),
        ("Per long break", "4".to_string()),
        ("Done today", state.pomodoro_done_today.to_string()),
    ];
    let sw = (body.right - body.left) / 4.0;
    if let (Ok(lf), Ok(vf), Ok(sbr), Ok(abr)) = (
        r.text_format(&settings.font_family, 9.8, false, 0),
        r.text_format(&settings.font_family, 11.4, true, 0),
        r.brush(sec, opacity),
        r.brush(amber, opacity),
    ) {
        for (i, (k, v)) in stats.iter().enumerate() {
            let x = body.left + (i as f32) * sw;
            r.draw_text(k, D2D_RECT_F { left: x, top: body.bottom - 32.0, right: x + sw, bottom: body.bottom - 18.0 }, &lf, &sbr);
            r.draw_text(v, D2D_RECT_F { left: x, top: body.bottom - 18.0, right: x + sw, bottom: body.bottom }, &vf, &abr);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_water_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let blue = RgbaColor::new(0.22, 0.56, 0.98, 1.0);
    let ml = user_data.water_log.ml;
    let goal = user_data.water_log.goal_ml.max(200);
    let pct = ((ml as f32 / goal as f32) * 100.0).clamp(0.0, 100.0);
    let cx = body.left + 64.0;
    let cy = body.top + 66.0;
    let rad = 46.0;

    if let (Ok(bg_r), Ok(fill_r)) = (r.brush(blue, 0.22 * opacity), r.brush(blue, 0.96 * opacity)) {
        r.render_target.DrawEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: cy }, radiusX: rad, radiusY: rad }, &bg_r, 6.0, None);
        let segs = ((pct / 100.0) * 24.0).round().max(1.0) as usize;
        let mut prev = D2D_POINT_2F { x: cx, y: cy - rad };
        for i in 1..=segs {
            let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / 24.0) * std::f32::consts::TAU;
            let np = D2D_POINT_2F { x: cx + ang.cos() * rad, y: cy + ang.sin() * rad };
            r.render_target.DrawLine(prev, np, &fill_r, 6.0, None);
            prev = np;
        }
    }
    if let (Ok(bf), Ok(sf), Ok(fgb), Ok(secb), Ok(bbr)) = (
        r.text_format(&settings.font_family, 15.0, true, 1),
        r.text_format(&settings.font_family, 11.0, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
        r.brush(blue, opacity),
    ) {
        r.draw_text(&format!("{:.1} L", ml as f32 / 1000.0), D2D_RECT_F { left: cx - 34.0, top: cy - 16.0, right: cx + 34.0, bottom: cy + 4.0 }, &bf, &fgb);
        r.draw_text(&format!("of {:.1} L", goal as f32 / 1000.0), D2D_RECT_F { left: cx - 34.0, top: cy + 4.0, right: cx + 34.0, bottom: cy + 20.0 }, &r.text_format(&settings.font_family, 10.0, false, 1).unwrap_or_else(|_| bf.clone()), &secb);

        let rx = body.left + 138.0;
        r.draw_text(&format!("{:.0}%  of today's goal", pct), D2D_RECT_F { left: rx, top: body.top + 12.0, right: body.right, bottom: body.top + 38.0 }, &r.text_format(&settings.font_family, 18.0, true, 0).unwrap_or(bf), &bbr);
        let to_go = goal.saturating_sub(ml) as f32 / 1000.0;
        r.draw_text(&format!("{:.1} L left to reach your target", to_go), D2D_RECT_F { left: rx, top: body.top + 40.0, right: body.right, bottom: body.top + 58.0 }, &sf, &secb);
    }

    // 8 Segmented Blue Bars
    let rx = body.left + 138.0;
    let bars = 8usize;
    let bw = ((body.right - rx - 16.0) / bars as f32).max(20.0);
    let filled_bars = ((pct / 100.0) * bars as f32).round() as usize;
    if let (Ok(onb), Ok(offb)) = (r.brush(blue, 0.94 * opacity), r.brush(fg, 0.14 * opacity)) {
        for i in 0..bars {
            let x0 = rx + (i as f32) * bw;
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x0, top: body.top + 68.0, right: x0 + bw - 5.0, bottom: body.top + 82.0 }, radiusX: 4.0, radiusY: 4.0 },
                if i < filled_bars { &onb } else { &offb },
            );
        }
    }

    draw_glass_pill_btn(r, D2D_RECT_F { left: rx, top: body.top + 98.0, right: rx + 96.0, bottom: body.top + 128.0 }, "+ 200 ml", HitAction::AddWaterMl(200), true, Some(blue), fg, opacity);
    draw_glass_pill_btn(r, D2D_RECT_F { left: rx + 104.0, top: body.top + 98.0, right: rx + 190.0, bottom: body.top + 128.0 }, "+ 500 ml", HitAction::AddWaterMl(500), false, None, fg, opacity);
    draw_glass_pill_btn(r, D2D_RECT_F { left: rx + 198.0, top: body.top + 98.0, right: rx + 266.0, bottom: body.top + 128.0 }, "Reset", HitAction::ResetWater, false, None, fg, opacity);
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_calendar_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let local = crate::renderer::local_system_time_pub();
    let grid_rc = D2D_RECT_F { left: body.left, top: body.top, right: body.left + 216.0, bottom: body.bottom };
    draw_glass_card(r, grid_rc, fg, opacity, 14.0);

    let month_name = match local.wMonth {
        1 => "January", 2 => "February", 3 => "March", 4 => "April", 5 => "May", 6 => "June",
        7 => "July", 8 => "August", 9 => "September", 10 => "October", 11 => "November", _ => "December",
    };
    let red = RgbaColor::new(0.95, 0.28, 0.30, 1.0);
    if let (Ok(mf), Ok(df), Ok(rbr), Ok(fgb), Ok(sbr)) = (
        r.text_format(&settings.font_family, 12.0, true, 0),
        r.text_format(&settings.font_family, 9.8, true, 1),
        r.brush(red, opacity),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text(month_name, D2D_RECT_F { left: grid_rc.left + 12.0, top: grid_rc.top + 6.0, right: grid_rc.right - 12.0, bottom: grid_rc.top + 22.0 }, &mf, &rbr);
        let cw = (grid_rc.right - grid_rc.left - 16.0) / 7.0;
        for (c, d) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            let x = grid_rc.left + 8.0 + (c as f32) * cw;
            r.draw_text(d, D2D_RECT_F { left: x, top: grid_rc.top + 22.0, right: x + cw, bottom: grid_rc.top + 35.0 }, &df, &sbr);
        }
        let first_sun = ((local.wDayOfWeek as i32 - ((local.wDay as i32 - 1) % 7)) + 7) % 7;
        let offset = (first_sun + 6) % 7;
        let dim = match local.wMonth {
            2 => if local.wYear % 4 == 0 { 29 } else { 28 },
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let wbr = r.brush(RgbaColor::new(1.0, 1.0, 1.0, 1.0), opacity).unwrap_or_else(|_| fgb.clone());
        for day in 1..=dim {
            let slot = offset + day - 1;
            let row = slot / 7;
            let col = slot % 7;
            if row >= 6 { break; }
            let x = grid_rc.left + 8.0 + (col as f32) * cw;
            let y = grid_rc.top + 37.0 + (row as f32) * 16.0;
            let drc = D2D_RECT_F { left: x, top: y, right: x + cw, bottom: y + 15.0 };
            if day == local.wDay as i32 {
                r.render_target.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: x + cw * 0.5, y: y + 7.5 }, radiusX: 7.5, radiusY: 7.5 }, &rbr);
            }
            r.draw_text(&day.to_string(), drc, &df, if day == local.wDay as i32 { &wbr } else { &fgb });
        }
    }

    let ag_rc = D2D_RECT_F { left: grid_rc.right + 12.0, top: body.top, right: body.right, bottom: body.bottom };
    draw_glass_card(r, ag_rc, fg, opacity, 14.0);
    if let (Ok(hf), Ok(sf), Ok(fgb), Ok(sbr)) = (
        r.text_format(&settings.font_family, 12.5, true, 0),
        r.text_format(&settings.font_family, 11.0, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text(&format!("Today · {} events", user_data.calendar_events.len()), D2D_RECT_F { left: ag_rc.left + 12.0, top: ag_rc.top + 8.0, right: ag_rc.right - 70.0, bottom: ag_rc.top + 28.0 }, &hf, &fgb);
        for (i, ev) in user_data.calendar_events.iter().take(4).enumerate() {
            let ey = ag_rc.top + 34.0 + (i as f32) * 24.0;
            r.draw_text(&format!("{}  {}", ev.time_label, ev.summary), D2D_RECT_F { left: ag_rc.left + 12.0, top: ey, right: ag_rc.right - 12.0, bottom: ey + 20.0 }, &sf, &fgb);
        }
        if user_data.calendar_events.is_empty() {
            r.draw_text("Sync an .ics link in Studio -> Notch Calendar", D2D_RECT_F { left: ag_rc.left + 12.0, top: ag_rc.top + 42.0, right: ag_rc.right - 12.0, bottom: ag_rc.top + 70.0 }, &sf, &sbr);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_weather_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    fg: RgbaColor,
    sec: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let live = storage::load_live_widgets_snapshot();
    let cx = body.left + 64.0;
    let cy = body.top + 66.0;
    let rad = 44.0;
    let mint = RgbaColor::new(0.28, 0.88, 0.62, 1.0);
    let amber = RgbaColor::new(0.96, 0.78, 0.16, 1.0);
    if let (Ok(bg_r), Ok(m_r), Ok(a_r)) = (r.brush(fg, 0.14 * opacity), r.brush(mint, opacity), r.brush(amber, opacity)) {
        r.render_target.DrawEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: cy }, radiusX: rad, radiusY: rad }, &bg_r, 5.5, None);
        for seg in 0..16 {
            let a0 = 2.2 + (seg as f32) * 0.27;
            let a1 = a0 + 0.28;
            r.render_target.DrawLine(
                D2D_POINT_2F { x: cx + a0.cos() * rad, y: cy + a0.sin() * rad },
                D2D_POINT_2F { x: cx + a1.cos() * rad, y: cy + a1.sin() * rad },
                if seg < 8 { &m_r } else { &a_r },
                5.5,
                None,
            );
        }
    }
    let has_weather = !live.weather_city.trim().is_empty();
    if let (Ok(tf), Ok(sf), Ok(fgb), Ok(sbr)) = (
        r.text_format(&settings.font_family, 22.0, true, 1),
        r.text_format(&settings.font_family, 10.2, false, 1),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        let deg_s = if has_weather { format!("{:.0}°", live.weather_temp_c) } else { "--°".to_string() };
        let cond_s = if has_weather { live.weather_cond.as_str() } else { "No city" };
        let loc_s = if has_weather {
            format!("{} · {:.0}°/{:.0}°", live.weather_city, live.weather_low_c, live.weather_high_c)
        } else {
            "City not configured".to_string()
        };
        r.draw_text(&deg_s, D2D_RECT_F { left: cx - 32.0, top: cy - 18.0, right: cx + 32.0, bottom: cy + 10.0 }, &tf, &fgb);
        r.draw_text(cond_s, D2D_RECT_F { left: cx - 34.0, top: cy + 8.0, right: cx + 34.0, bottom: cy + 24.0 }, &sf, &sbr);
        r.draw_text(&loc_s, D2D_RECT_F { left: body.left, top: body.bottom - 18.0, right: body.left + 132.0, bottom: body.bottom }, &sf, &sbr);
    }

    // 4-day Horizontal Range Gradient Bars on Right (or empty prompt if no city set)
    let rx = body.left + 148.0;
    if !has_weather {
        let e_rc = D2D_RECT_F { left: rx, top: body.top + 8.0, right: body.right - 8.0, bottom: body.bottom - 10.0 };
        draw_glass_card(r, e_rc, fg, opacity, 14.0);
        if let (Ok(hf), Ok(sf), Ok(fgb), Ok(sbr)) = (
            r.text_format(&settings.font_family, 12.0, true, 0),
            r.text_format(&settings.font_family, 10.6, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text("No Weather City Configured", D2D_RECT_F { left: e_rc.left + 14.0, top: e_rc.top + 16.0, right: e_rc.right - 14.0, bottom: e_rc.top + 38.0 }, &hf, &fgb);
            r.draw_text("Set your city in Control Center -> Focus, Finance & World to load live local conditions and 7-day forecast.", D2D_RECT_F { left: e_rc.left + 14.0, top: e_rc.top + 42.0, right: e_rc.right - 14.0, bottom: e_rc.bottom - 14.0 }, &sf, &sbr);
        }
        return;
    }
    let items: Vec<String> = if live.weather_7day.is_empty() {
        vec!["Fetching live 7-day forecast...".into()]
    } else {
        live.weather_7day.iter().take(4).cloned().collect()
    };
    if let (Ok(lf), Ok(fgb)) = (r.text_format(&settings.font_family, 11.2, true, 0), r.brush(fg, opacity)) {
        for (i, line) in items.iter().enumerate() {
            let y0 = body.top + 12.0 + (i as f32) * 30.0;
            r.draw_text(line, D2D_RECT_F { left: rx, top: y0, right: rx + 170.0, bottom: y0 + 22.0 }, &lf, &fgb);
            let bar_rc = D2D_RECT_F { left: rx + 176.0, top: y0 + 8.0, right: body.right - 8.0, bottom: y0 + 14.0 };
            if let Ok(tbr) = r.brush(fg, 0.14 * opacity) {
                r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: bar_rc, radiusX: 3.0, radiusY: 3.0 }, &tbr);
            }
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: 0.25, g: 0.88, b: 0.58, a: opacity } },
                D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: 0.96, g: 0.78, b: 0.18, a: opacity } },
            ];
            if let Ok(sc) = r.render_target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
                let w = bar_rc.right - bar_rc.left;
                let fill_rc = D2D_RECT_F { left: bar_rc.left + w * 0.15, top: bar_rc.top, right: bar_rc.right - w * (0.1 + i as f32 * 0.04), bottom: bar_rc.bottom };
                let lp = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: fill_rc.left, y: fill_rc.top }, endPoint: D2D_POINT_2F { x: fill_rc.right, y: fill_rc.top } };
                if let Ok(lbr) = r.render_target.CreateLinearGradientBrush(&lp, None, &sc) {
                    r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: fill_rc, radiusX: 3.0, radiusY: 3.0 }, &lbr);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_finance_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let inc: f64 = user_data.finance.entries.iter().filter(|e| e.is_income).map(|e| e.amount).sum();
    let exp: f64 = user_data.finance.entries.iter().filter(|e| !e.is_income).map(|e| e.amount).sum();
    let bal = inc - exp;
    let sym = &user_data.finance.currency_symbol;
    let grn = RgbaColor::new(0.18, 0.82, 0.48, 1.0);
    let coral = RgbaColor::new(0.95, 0.42, 0.36, 1.0);

    let left_rc = D2D_RECT_F { left: body.left, top: body.top, right: body.left + 258.0, bottom: body.bottom };
    draw_glass_card(r, left_rc, fg, opacity, 14.0);
    if let (Ok(sf), Ok(bf), Ok(fgb), Ok(sbr)) = (
        r.text_format(&settings.font_family, 10.2, false, 0),
        r.text_format(&settings.font_family, 21.0, true, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        let inc_u = inc.max(0.0).round() as u64;
        let exp_u = exp.max(0.0).round() as u64;
        r.draw_text("BALANCE THIS MONTH", D2D_RECT_F { left: left_rc.left + 12.0, top: left_rc.top + 10.0, right: left_rc.right - 12.0, bottom: left_rc.top + 24.0 }, &sf, &sbr);
        r.draw_text(&format!("{sym} {bal:.2}"), D2D_RECT_F { left: left_rc.left + 12.0, top: left_rc.top + 24.0, right: left_rc.right - 12.0, bottom: left_rc.top + 54.0 }, &bf, &fgb);
        r.draw_text(&format!("Income: {sym}{inc_u}   Expense: {sym}{exp_u}"), D2D_RECT_F { left: left_rc.left + 12.0, top: left_rc.top + 60.0, right: left_rc.right - 12.0, bottom: left_rc.top + 78.0 }, &sf, &fgb);
    }
    let ratio = if user_data.finance.monthly_budget > 0.0 {
        (exp / user_data.finance.monthly_budget).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let b_rc = D2D_RECT_F { left: left_rc.left + 12.0, top: left_rc.bottom - 26.0, right: left_rc.right - 12.0, bottom: left_rc.bottom - 16.0 };
    if let (Ok(tbr), Ok(fbr)) = (r.brush(fg, 0.14 * opacity), r.brush(if ratio > 0.85 { coral } else { grn }, opacity)) {
        r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: b_rc, radiusX: 4.0, radiusY: 4.0 }, &tbr);
        if ratio > 0.0 {
            r.render_target.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { right: b_rc.left + (b_rc.right - b_rc.left) * ratio, ..b_rc }, radiusX: 4.0, radiusY: 4.0 }, &fbr);
        }
    }

    let rx = left_rc.right + 12.0;
    let is_inc = state.finance_is_income;
    draw_glass_pill_btn(r, D2D_RECT_F { left: rx, top: body.top, right: rx + 104.0, bottom: body.top + 28.0 }, if is_inc { "Mode: Income" } else { "Mode: Expense" }, HitAction::ToggleFinanceType, true, Some(if is_inc { grn } else { coral }), fg, opacity);
    if !user_data.finance.entries.is_empty() {
        draw_glass_pill_btn(r, D2D_RECT_F { left: rx + 110.0, top: body.top, right: rx + 174.0, bottom: body.top + 28.0 }, "Clear", HitAction::ClearFinance, false, None, fg, opacity);
    }
    if let (Ok(sf), Ok(sbr)) = (r.text_format(&settings.font_family, 10.6, false, 0), r.brush(sec, opacity)) {
        r.draw_text("Quick Log 1-Tap Presets:", D2D_RECT_F { left: rx, top: body.top + 36.0, right: body.right, bottom: body.top + 54.0 }, &sf, &sbr);
    }
    let presets = if is_inc {
        [("Freelance +50", 0usize), ("Bonus +100", 1), ("Refund +20", 2), ("Sale +40", 3)]
    } else {
        [("Coffee -5", 0usize), ("Lunch -14", 1), ("Fuel -30", 2), ("Transit -8", 3)]
    };
    let pw = (body.right - rx - 8.0) * 0.5;
    for (i, (lbl, idx)) in presets.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let x0 = rx + (col as f32) * (pw + 8.0);
        let y0 = body.top + 58.0 + (row as f32) * 34.0;
        draw_glass_pill_btn(r, D2D_RECT_F { left: x0, top: y0, right: x0 + pw, bottom: y0 + 28.0 }, lbl, HitAction::LogFinancePreset(*idx), false, None, fg, opacity);
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_transfer_page(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let url = if let Some((ref u, _, _)) = state.active_beam_qr {
        u.clone()
    } else {
        let shelf_p = storage::shelf_dir();
        let _ = desktop_tools::get_or_start_beam_qr(&shelf_p);
        "Scan QR on same Wi-Fi".to_string()
    };
    if let Some((_, size, ref modules)) = state.active_beam_qr {
        let matrix = qr::QrMatrix { size, modules: modules.clone() };
        glass::draw_qr_matrix(&r.render_target, D2D_RECT_F { left: body.left + 4.0, top: body.top + 2.0, right: body.left + 124.0, bottom: body.top + 122.0 }, &matrix, true);
    }
    let rx = body.left + 138.0;
    let card = D2D_RECT_F { left: rx, top: body.top, right: body.right, bottom: body.top + 68.0 };
    draw_glass_card(r, card, fg, opacity, 14.0);
    if let (Ok(hf), Ok(sf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 13.0, true, 0),
        r.text_format(&settings.font_family, 10.6, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("Waiting for Phone / PC Transfer", D2D_RECT_F { left: card.left + 14.0, top: card.top + 10.0, right: card.right - 14.0, bottom: card.top + 30.0 }, &hf, &fgb);
        r.draw_text("Detected  ->  Receiving  ->  Saved", D2D_RECT_F { left: card.left + 14.0, top: card.top + 32.0, right: card.right - 14.0, bottom: card.top + 52.0 }, &sf, &secb);
        r.draw_text(&url, D2D_RECT_F { left: rx, top: body.top + 76.0, right: body.right, bottom: body.top + 96.0 }, &sf, &fgb);
    }
    draw_glass_pill_btn(
        r,
        D2D_RECT_F { left: rx, top: body.bottom - 32.0, right: rx + 100.0, bottom: body.bottom - 4.0 },
        if state.transfer_send_mode { "Mode: Send" } else { "Mode: Receive" },
        HitAction::ToggleTransferMode,
        true,
        Some(accent),
        fg,
        opacity,
    );
}
