use lumora_core::{LumoraUserData, RgbaColor, Settings};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;

use crate::qr;
use crate::renderer::{HitAction, HitTarget, IslandRenderer};
use crate::state::SharedState;

pub fn enabled_modules(settings: &Settings) -> Vec<&'static str> {
    let mut out = Vec::new();
    for id in &settings.module_order {
        if settings.disabled_modules.iter().any(|d| d == id) {
            continue;
        }
        let canon = match id.as_str() {
            "overview" => "overview",
            "shelf" => {
                if settings.file_tray { "shelf" } else { continue }
            }
            "clipboard" => {
                if settings.clipboard { "clipboard" } else { continue }
            }
            "drop" => {
                if settings.lumora_drop_enabled { "drop" } else { continue }
            }
            "focus" => {
                if settings.timer || settings.notes_enabled { "focus" } else { continue }
            }
            "system" => {
                if settings.hardware_monitor || settings.screen_time_enabled { "system" } else { continue }
            }
            "weather" => "weather",
            _ => continue,
        };
        if !out.contains(&canon) {
            out.push(canon);
        }
    }
    if out.is_empty() {
        out.push("overview");
    }
    out
}

fn module_label(id: &str) -> &'static str {
    match id {
        "overview" => "Overview",
        "shelf" => "Shelf",
        "clipboard" => "Clipboard",
        "drop" => "Drop",
        "focus" => "Focus",
        "system" => "System",
        "weather" => "Units",
        _ => "Overview",
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_expanded_v2(
    r: &mut IslandRenderer,
    rect: D2D_RECT_F,
    state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    active_tab: usize,
    settings: &Settings,
    opacity: f32,
) {
    if state.command_bar.active {
        draw_command_bar(r, rect, state, fg, sec, accent, settings, opacity);
        return;
    }

    let tabs = enabled_modules(settings);
    let idx = active_tab % tabs.len();
    let active_id = tabs[idx];

    let tab_w = ((rect.right - rect.left - 32.0) / (tabs.len() as f32)).min(84.0);
    for (i, &id) in tabs.iter().enumerate() {
        let trc = D2D_RECT_F {
            left: rect.left + 16.0 + (i as f32) * tab_w,
            top: rect.top + 10.0,
            right: rect.left + 16.0 + ((i + 1) as f32) * tab_w - 4.0,
            bottom: rect.top + 32.0,
        };
        r.hit_targets.push(HitTarget {
            rect: trc,
            action: HitAction::SelectTab(i),
        });
        if i == idx {
            if let Ok(pill_br) = r.brush(accent, 0.22 * opacity) {
                r.render_target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: trc,
                        radiusX: 7.0,
                        radiusY: 7.0,
                    },
                    &pill_br,
                );
            }
        }
        if let (Ok(fmt), Ok(br)) = (
            r.text_format(&settings.font_family, 10.5 * settings.text_scale, i == idx, 1),
            r.brush(if i == idx { fg } else { sec }, opacity),
        ) {
            r.draw_text(module_label(id), trc, &fmt, &br);
        }
    }

    let body = D2D_RECT_F {
        left: rect.left + 18.0,
        top: rect.top + 42.0,
        right: rect.right - 18.0,
        bottom: rect.bottom - 14.0,
    };

    match active_id {
        "overview" => draw_overview(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "shelf" => draw_shelf(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "clipboard" => draw_clipboard(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "drop" => draw_drop(r, body, state, fg, sec, accent, settings, opacity),
        "focus" => draw_focus(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "system" => draw_system(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "weather" => draw_weather_units(r, body, state, fg, sec, accent, settings, opacity),
        _ => {}
    }
}

unsafe fn draw_btn(
    r: &mut IslandRenderer,
    rc: D2D_RECT_F,
    label: &str,
    action: HitAction,
    active: bool,
    fg: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    r.hit_targets.push(HitTarget { rect: rc, action });
    if let (Ok(bg), Ok(bd), Ok(fmt), Ok(tbr)) = (
        r.brush(accent, if active { 0.28 * opacity } else { 0.14 * opacity }),
        r.brush(accent, if active { 0.72 * opacity } else { 0.40 * opacity }),
        r.text_format(&settings.font_family, 11.0, true, 1),
        r.brush(fg, opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: rc,
            radiusX: 8.0,
            radiusY: 8.0,
        };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        r.draw_text(label, rc, &fmt, &tbr);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_overview(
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
    // Top Identity Strip: Circular Avatar + Vertically Centered User Name + Control Center button
    let strip = D2D_RECT_F {
        left: body.left,
        top: body.top,
        right: body.right,
        bottom: body.top + 48.0,
    };
    if let (Ok(bg), Ok(bd)) = (
        r.brush(accent, 0.12 * opacity),
        r.brush(accent, 0.28 * opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect: strip,
            radiusX: 11.0,
            radiusY: 11.0,
        };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
    }

    r.draw_avatar_circle(
        strip.left + 24.0,
        (strip.top + strip.bottom) * 0.5,
        15.0,
        settings,
        accent,
        fg,
        opacity,
    );

    if let (Ok(fmt), Ok(fg_br)) = (
        r.text_format(&settings.font_family, 15.0 * settings.text_scale, true, 1),
        r.brush(fg, opacity),
    ) {
        r.draw_text(
            &settings.display_name,
            D2D_RECT_F {
                left: strip.left + 44.0,
                top: strip.top,
                right: strip.right - 120.0,
                bottom: strip.bottom,
            },
            &fmt,
            &fg_br,
        );
    }

    draw_btn(
        r,
        D2D_RECT_F {
            left: strip.right - 114.0,
            top: strip.top + 9.0,
            right: strip.right - 8.0,
            bottom: strip.bottom - 9.0,
        },
        "Control Center",
        HitAction::OpenControl,
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    // Three summary tiles below
    let cw = (body.right - body.left - 16.0) / 3.0;
    let total_secs: u64 = user_data.screen_time.today_seconds.values().sum();
    let st_label = if total_secs >= 3600 {
        format!("{}h {:02}m", total_secs / 3600, (total_secs % 3600) / 60)
    } else {
        format!("{}m", total_secs / 60)
    };
    let timer_label = if state.timer.running {
        let rem = state.timer.remaining_sec.ceil() as u32;
        format!("{:02}:{:02}", rem / 60, rem % 60)
    } else {
        "Ready".to_string()
    };
    let cpu_label = format!(
        "{:.0}% | {:.0}% RAM",
        state.hardware.cpu_percent, state.hardware.ram_percent
    );

    let tiles = [
        ("Screen Time", st_label, format!("{} parked files", user_data.shelf_items.len())),
        ("Focus", timer_label, format!("{} notes", user_data.notes.len())),
        ("System", cpu_label, format!("Battery {}%", state.battery.percent)),
    ];

    for (i, (k, v, s)) in tiles.iter().enumerate() {
        let rc = D2D_RECT_F {
            left: body.left + (i as f32) * (cw + 8.0),
            top: body.top + 56.0,
            right: body.left + (i as f32) * (cw + 8.0) + cw,
            bottom: body.bottom,
        };
        if let (Ok(bg), Ok(bd)) = (
            r.brush(fg, 0.05 * opacity),
            r.brush(sec, 0.18 * opacity),
        ) {
            let rr = D2D1_ROUNDED_RECT {
                rect: rc,
                radiusX: 10.0,
                radiusY: 10.0,
            };
            r.render_target.FillRoundedRectangle(&rr, &bg);
            r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        }
        if let (Ok(kf), Ok(vf), Ok(sf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 10.0, true, 0),
            r.text_format(&settings.font_family, 14.0, true, 0),
            r.text_format(&settings.font_family, 10.5, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text(k, D2D_RECT_F { left: rc.left + 10.0, top: rc.top + 8.0, right: rc.right - 8.0, bottom: rc.top + 22.0 }, &kf, &secb);
            r.draw_text(v, D2D_RECT_F { left: rc.left + 10.0, top: rc.top + 26.0, right: rc.right - 8.0, bottom: rc.top + 48.0 }, &vf, &fgb);
            r.draw_text(s, D2D_RECT_F { left: rc.left + 10.0, top: rc.top + 50.0, right: rc.right - 8.0, bottom: rc.bottom - 6.0 }, &sf, &secb);
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_shelf(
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
    draw_btn(
        r,
        D2D_RECT_F { left: body.left, top: body.top, right: body.left + 72.0, bottom: body.top + 26.0 },
        "Work",
        HitAction::ShelfStack(true),
        state.active_shelf_stack == "Work",
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.left + 80.0, top: body.top, right: body.left + 152.0, bottom: body.top + 26.0 },
        "Temp",
        HitAction::ShelfStack(false),
        state.active_shelf_stack == "Temp",
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 84.0, top: body.top, right: body.right, bottom: body.top + 26.0 },
        "Clear Stack",
        HitAction::ClearShelfStack,
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    let items: Vec<(usize, &lumora_core::ShelfItem)> = user_data
        .shelf_items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.stack == state.active_shelf_stack)
        .take(3)
        .collect();

    if items.is_empty() {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, false, 1),
            r.brush(sec, opacity),
        ) {
            r.draw_text(
                "Drag any file to the top edge to park it here",
                D2D_RECT_F { left: body.left, top: body.top + 36.0, right: body.right, bottom: body.bottom },
                &fmt,
                &secb,
            );
        }
        return;
    }

    for (row, (orig_idx, item)) in items.iter().enumerate() {
        let ry = body.top + 34.0 + (row as f32) * 30.0;
        let row_rc = D2D_RECT_F { left: body.left, top: ry, right: body.right - 68.0, bottom: ry + 26.0 };
        r.hit_targets.push(HitTarget {
            rect: row_rc,
            action: HitAction::OpenShelfItem(*orig_idx),
        });
        if let (Ok(bg), Ok(fmt), Ok(fgb)) = (
            r.brush(fg, 0.06 * opacity),
            r.text_format(&settings.font_family, 11.5, false, 0),
            r.brush(fg, opacity),
        ) {
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 },
                &bg,
            );
            let kb = (item.size_bytes / 1024).max(1);
            let txt = format!("{}  ({} KB)", item.name, kb);
            r.draw_text(&txt, D2D_RECT_F { left: row_rc.left + 8.0, right: row_rc.right - 8.0, ..row_rc }, &fmt, &fgb);
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 62.0, top: ry, right: body.right, bottom: ry + 26.0 },
            "Remove",
            HitAction::RemoveShelfItem(*orig_idx),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_clipboard(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    _state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    if settings.privacy_shield {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, true, 1),
            r.brush(accent, opacity),
        ) {
            r.draw_text("Clipboard hidden while Screen-Share Shield is active", body, &fmt, &secb);
        }
        return;
    }

    if user_data.clipboard_items.is_empty() {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, false, 1),
            r.brush(sec, opacity),
        ) {
            r.draw_text("Copied text, links, and images appear here", body, &fmt, &secb);
        }
        return;
    }

    for (row, item) in user_data.clipboard_items.iter().take(4).enumerate() {
        let ry = body.top + (row as f32) * 30.0;
        let row_rc = D2D_RECT_F { left: body.left, top: ry, right: body.right - 108.0, bottom: ry + 26.0 };
        r.hit_targets.push(HitTarget {
            rect: row_rc,
            action: HitAction::CopyClip(item.id),
        });
        if let (Ok(bg), Ok(fmt), Ok(fgb)) = (
            r.brush(fg, 0.05 * opacity),
            r.text_format(&settings.font_family, 11.0, false, 0),
            r.brush(fg, opacity),
        ) {
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 },
                &bg,
            );
            let preview: String = item.text.chars().take(42).collect();
            let line = format!("[{}] {}", item.kind, preview);
            r.draw_text(&line, D2D_RECT_F { left: row_rc.left + 8.0, right: row_rc.right - 8.0, ..row_rc }, &fmt, &fgb);
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 102.0, top: ry, right: body.right - 52.0, bottom: ry + 26.0 },
            if item.pinned { "Pinned" } else { "Pin" },
            HitAction::PinClip(item.id),
            item.pinned,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 48.0, top: ry, right: body.right, bottom: ry + 26.0 },
            "Copy",
            HitAction::CopyClip(item.id),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_drop(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let url = if state.lan_drop.url.is_empty() {
        "Starting Wi-Fi drop..."
    } else {
        &state.lan_drop.url
    };
    let matrix = qr::encode_qr(url);
    let qr_sz = 104.0;
    let qx = body.left + 4.0;
    let qy = body.top + 8.0;

    if let Ok(white_br) = r.brush(RgbaColor::new(1.0, 1.0, 1.0, 1.0), opacity) {
        r.render_target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: qx, top: qy, right: qx + qr_sz, bottom: qy + qr_sz },
                radiusX: 8.0,
                radiusY: 8.0,
            },
            &white_br,
        );
    }
    if let Ok(dark_br) = r.brush(RgbaColor::new(0.02, 0.03, 0.06, 1.0), opacity) {
        let pad = 7.0;
        let cell = (qr_sz - pad * 2.0) / (matrix.size as f32);
        for row in 0..matrix.size {
            for col in 0..matrix.size {
                if matrix.modules[row * matrix.size + col] {
                    let rc = D2D_RECT_F {
                        left: qx + pad + (col as f32) * cell,
                        top: qy + pad + (row as f32) * cell,
                        right: qx + pad + ((col + 1) as f32) * cell,
                        bottom: qy + pad + ((row + 1) as f32) * cell,
                    };
                    r.render_target.FillRectangle(&rc, &dark_br);
                }
            }
        }
    }

    let info_left = qx + qr_sz + 14.0;
    if let (Ok(tf), Ok(sf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 13.0, true, 0),
        r.text_format(&settings.font_family, 11.0, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("Lumora Drop", D2D_RECT_F { left: info_left, top: body.top + 8.0, right: body.right, bottom: body.top + 28.0 }, &tf, &fgb);
        r.draw_text("Scan QR with phone camera over Wi-Fi", D2D_RECT_F { left: info_left, top: body.top + 28.0, right: body.right, bottom: body.top + 46.0 }, &sf, &secb);
        r.draw_text(url, D2D_RECT_F { left: info_left, top: body.top + 48.0, right: body.right, bottom: body.top + 66.0 }, &sf, &fgb);
        r.draw_text(&state.lan_drop.last_event, D2D_RECT_F { left: info_left, top: body.top + 96.0, right: body.right, bottom: body.bottom }, &sf, &secb);
    }

    let pin_lbl = if settings.lumora_drop_pin && !state.lan_drop.pin.is_empty() {
        format!("PIN: {} (ON)", state.lan_drop.pin)
    } else {
        "PIN: OFF".to_string()
    };
    draw_btn(
        r,
        D2D_RECT_F { left: info_left, top: body.top + 68.0, right: info_left + 122.0, bottom: body.top + 92.0 },
        &pin_lbl,
        HitAction::ToggleDropPin,
        settings.lumora_drop_pin,
        fg,
        accent,
        settings,
        opacity,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_focus(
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
    let presets = [(300u32, "5m Focus"), (900u32, "15m Sprint"), (1500u32, "25m Deep")];
    let left_w = (body.right - body.left) * 0.48;
    let bw = (left_w - 8.0) / 3.0;
    for (i, (secs, lbl)) in presets.iter().enumerate() {
        draw_btn(
            r,
            D2D_RECT_F {
                left: body.left + (i as f32) * (bw + 4.0),
                top: body.top + 4.0,
                right: body.left + (i as f32) * (bw + 4.0) + bw,
                bottom: body.top + 36.0,
            },
            lbl,
            HitAction::TimerPreset(*secs),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
    }

    if state.timer.running {
        let rem = state.timer.remaining_sec.ceil() as u32;
        let status = format!("{:02}:{:02}", rem / 60, rem % 60);
        if let (Ok(fmt), Ok(fgb)) = (
            r.text_format(&settings.font_family, 18.0, true, 0),
            r.brush(fg, opacity),
        ) {
            r.draw_text(
                &status,
                D2D_RECT_F { left: body.left, top: body.top + 48.0, right: body.left + 84.0, bottom: body.top + 82.0 },
                &fmt,
                &fgb,
            );
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + 84.0, top: body.top + 50.0, right: body.left + 144.0, bottom: body.top + 80.0 },
            if state.timer.paused { "Resume" } else { "Pause" },
            HitAction::TimerTogglePause,
            state.timer.paused,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + 148.0, top: body.top + 50.0, right: body.left + left_w, bottom: body.top + 80.0 },
            "Reset",
            HitAction::TimerStop,
            false,
            fg,
            accent,
            settings,
            opacity,
        );
    } else if let (Ok(fmt), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.5, false, 0),
        r.brush(sec, opacity),
    ) {
        r.draw_text(
            "Pick a preset to start",
            D2D_RECT_F { left: body.left, top: body.top + 54.0, right: body.left + left_w, bottom: body.top + 80.0 },
            &fmt,
            &secb,
        );
    }

    // Checklist / Notes column on right
    let rx = body.left + left_w + 14.0;
    if let (Ok(hf), Ok(nf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.text_format(&settings.font_family, 11.0, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("Checklist", D2D_RECT_F { left: rx, top: body.top + 2.0, right: body.right, bottom: body.top + 20.0 }, &hf, &secb);
        if user_data.notes.is_empty() {
            r.draw_text("Add tasks in Control Center", D2D_RECT_F { left: rx, top: body.top + 26.0, right: body.right, bottom: body.top + 48.0 }, &nf, &secb);
        } else {
            for (i, note) in user_data.notes.iter().take(4).enumerate() {
                let ny = body.top + 22.0 + (i as f32) * 23.0;
                let nrc = D2D_RECT_F { left: rx, top: ny, right: body.right, bottom: ny + 21.0 };
                r.hit_targets.push(HitTarget {
                    rect: nrc,
                    action: HitAction::ToggleNote(note.id),
                });
                let mark = if note.done { "[x]" } else { "[ ]" };
                let line = format!("{mark} {}", note.text);
                r.draw_text(&line, nrc, &nf, if note.done { &secb } else { &fgb });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_system(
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
    let left_w = (body.right - body.left) * 0.52;
    let spark_rc = D2D_RECT_F { left: body.left, top: body.top + 4.0, right: body.left + left_w, bottom: body.top + 56.0 };
    if let (Ok(bg), Ok(lbr), Ok(tf), Ok(fgb)) = (
        r.brush(fg, 0.04 * opacity),
        r.brush(accent, opacity),
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.brush(fg, opacity),
    ) {
        r.render_target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: spark_rc, radiusX: 8.0, radiusY: 8.0 },
            &bg,
        );
        let cpu_txt = format!("CPU {:.0}%   RAM {:.0}%", state.hardware.cpu_percent, state.hardware.ram_percent);
        r.draw_text(&cpu_txt, D2D_RECT_F { left: spark_rc.left + 8.0, top: spark_rc.top + 2.0, right: spark_rc.right - 8.0, bottom: spark_rc.top + 20.0 }, &tf, &fgb);

        let pts = &state.hardware.cpu_history;
        if pts.len() >= 2 {
            let step_x = (spark_rc.right - spark_rc.left - 16.0) / ((pts.len() - 1) as f32);
            for w in 0..pts.len() - 1 {
                let x1 = spark_rc.left + 8.0 + (w as f32) * step_x;
                let y1 = spark_rc.bottom - 6.0 - (pts[w].clamp(0.0, 100.0) / 100.0) * 24.0;
                let x2 = spark_rc.left + 8.0 + ((w + 1) as f32) * step_x;
                let y2 = spark_rc.bottom - 6.0 - (pts[w + 1].clamp(0.0, 100.0) / 100.0) * 24.0;
                r.render_target.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x2, y: y2 }, &lbr, 1.8, None);
            }
        }
    }

    if let (Ok(sf), Ok(secb)) = (
        r.text_format(&settings.font_family, 10.5, false, 0),
        r.brush(sec, opacity),
    ) {
        let bt = if state.bluetooth.connected {
            format!("{} ({}%)", state.bluetooth.device_name, state.bluetooth.battery_percent.unwrap_or(100))
        } else {
            format!("RAM {:.1}/{:.0} GB", state.hardware.ram_used_gb, state.hardware.ram_total_gb)
        };
        r.draw_text(&bt, D2D_RECT_F { left: body.left, top: body.top + 64.0, right: body.left + left_w, bottom: body.top + 84.0 }, &sf, &secb);
    }

    // App screen time top 4 on right
    let rx = body.left + left_w + 14.0;
    let mut apps: Vec<(&String, &u64)> = user_data.screen_time.today_seconds.iter().collect();
    apps.sort_by(|a, b| b.1.cmp(a.1));
    if let (Ok(hf), Ok(sf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.text_format(&settings.font_family, 10.5, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("App Screen Time", D2D_RECT_F { left: rx, top: body.top + 2.0, right: body.right, bottom: body.top + 20.0 }, &hf, &secb);
        if apps.is_empty() {
            r.draw_text("Tracking active windows...", D2D_RECT_F { left: rx, top: body.top + 24.0, right: body.right, bottom: body.top + 44.0 }, &sf, &secb);
        } else {
            for (i, (app, secs)) in apps.iter().take(4).enumerate() {
                let ay = body.top + 22.0 + (i as f32) * 21.0;
                let mins = *secs / 60;
                let line = if mins >= 60 {
                    format!("{app}: {}h {:02}m", mins / 60, mins % 60)
                } else {
                    format!("{app}: {mins}m")
                };
                r.draw_text(&line, D2D_RECT_F { left: rx, top: ay, right: body.right, bottom: ay + 20.0 }, &sf, &fgb);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_weather_units(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let temp = if state.temp_fahrenheit { "81 F" } else { "27 C" };
    if let (Ok(hf), Ok(vf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.text_format(&settings.font_family, 18.0, true, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("Weather", D2D_RECT_F { left: body.left, top: body.top + 4.0, right: body.left + 120.0, bottom: body.top + 22.0 }, &hf, &secb);
        r.draw_text(temp, D2D_RECT_F { left: body.left, top: body.top + 26.0, right: body.left + 120.0, bottom: body.top + 56.0 }, &vf, &fgb);
    }
    draw_btn(
        r,
        D2D_RECT_F { left: body.left, top: body.top + 66.0, right: body.left + 72.0, bottom: body.top + 92.0 },
        if state.temp_fahrenheit { "Switch C" } else { "Switch F" },
        HitAction::ToggleTempUnit,
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    let cx = body.left + 148.0;
    let mode_name = match state.converter_mode % 3 {
        0 => "px -> rem",
        1 => "km -> mi",
        _ => "MB -> GiB",
    };
    let conv_out = match state.converter_mode % 3 {
        0 => format!("{:.0} px = {:.3} rem", state.converter_value, state.converter_value / 16.0),
        1 => format!("{:.1} km = {:.2} mi", state.converter_value, state.converter_value * 0.621371),
        _ => format!("{:.0} MB = {:.3} GiB", state.converter_value, state.converter_value / 1024.0),
    };
    if let (Ok(hf), Ok(vf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.text_format(&settings.font_family, 14.0, true, 0),
        r.brush(accent, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("Unit Converter", D2D_RECT_F { left: cx, top: body.top + 4.0, right: body.right, bottom: body.top + 22.0 }, &hf, &secb);
        r.draw_text(&conv_out, D2D_RECT_F { left: cx, top: body.top + 28.0, right: body.right, bottom: body.top + 54.0 }, &vf, &fgb);
    }
    draw_btn(
        r,
        D2D_RECT_F { left: cx, top: body.top + 66.0, right: cx + 92.0, bottom: body.top + 92.0 },
        mode_name,
        HitAction::CycleConvMode,
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: cx + 98.0, top: body.top + 66.0, right: cx + 136.0, bottom: body.top + 92.0 },
        "-16",
        HitAction::StepConvVal(-16),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: cx + 142.0, top: body.top + 66.0, right: cx + 180.0, bottom: body.top + 92.0 },
        "+16",
        HitAction::StepConvVal(16),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_command_bar(
    r: &mut IslandRenderer,
    rect: D2D_RECT_F,
    state: &SharedState,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    if let (Ok(tf), Ok(qf), Ok(of), Ok(fgb), Ok(secb), Ok(accb), Ok(box_bg)) = (
        r.text_format(&settings.font_family, 11.5, true, 0),
        r.text_format("Consolas", 14.0, false, 0),
        r.text_format(&settings.font_family, 13.0, true, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
        r.brush(accent, opacity),
        r.brush(fg, 0.07 * opacity),
    ) {
        r.draw_text("Quick Command", D2D_RECT_F { left: rect.left + 18.0, top: rect.top + 12.0, right: rect.right - 90.0, bottom: rect.top + 32.0 }, &tf, &accb);
        draw_btn(
            r,
            D2D_RECT_F { left: rect.right - 78.0, top: rect.top + 10.0, right: rect.right - 16.0, bottom: rect.top + 32.0 },
            "Close",
            HitAction::CloseCommandBar,
            false,
            fg,
            accent,
            settings,
            opacity,
        );
        let inp_rc = D2D_RECT_F { left: rect.left + 18.0, top: rect.top + 42.0, right: rect.right - 18.0, bottom: rect.top + 80.0 };
        r.render_target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: inp_rc, radiusX: 9.0, radiusY: 9.0 },
            &box_bg,
        );
        let qdisp = if state.command_bar.query.is_empty() {
            "Type: = 1450 * 0.18"
        } else {
            &state.command_bar.query
        };
        r.draw_text(
            qdisp,
            D2D_RECT_F { left: inp_rc.left + 12.0, right: inp_rc.right - 12.0, ..inp_rc },
            &qf,
            if state.command_bar.query.is_empty() { &secb } else { &fgb },
        );
        r.draw_text(
            &state.command_bar.output,
            D2D_RECT_F { left: rect.left + 18.0, top: rect.top + 92.0, right: rect.right - 18.0, bottom: rect.bottom - 14.0 },
            &of,
            &fgb,
        );
    }
}
