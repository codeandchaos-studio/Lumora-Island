use lumora_core::{LumoraUserData, RgbaColor, Settings};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;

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
            "focus" => {
                if settings.timer || settings.notes_enabled { "focus" } else { continue }
            }
            "system" => {
                if settings.hardware_monitor || settings.screen_time_enabled { "system" } else { continue }
            }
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
        "focus" => "Focus",
        "system" => "System",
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
        draw_command_bar(r, rect, state, user_data, fg, sec, accent, settings, opacity);
        return;
    }

    let tabs = enabled_modules(settings);
    let idx = active_tab % tabs.len();
    let active_id = tabs[idx];

    let close_w = 46.0;
    let tab_area_w = (rect.right - rect.left - 36.0 - close_w).max(180.0);
    let tab_w = (tab_area_w / (tabs.len() as f32)).min(88.0);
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
                    &D2D1_ROUNDED_RECT { rect: trc, radiusX: 7.0, radiusY: 7.0 },
                    &pill_br,
                );
            }
        }
        if let (Ok(fmt), Ok(br)) = (
            r.text_format(&settings.font_family, 10.8 * settings.text_scale, i == idx, 1),
            r.brush(if i == idx { fg } else { sec }, opacity),
        ) {
            r.draw_text(module_label(id), trc, &fmt, &br);
        }
    }

    draw_btn(
        r,
        D2D_RECT_F {
            left: rect.right - close_w - 14.0,
            top: rect.top + 10.0,
            right: rect.right - 14.0,
            bottom: rect.top + 32.0,
        },
        "Close",
        HitAction::CollapseNotch,
        false,
        sec,
        accent,
        settings,
        opacity,
    );

    let body = D2D_RECT_F {
        left: rect.left + 16.0,
        top: rect.top + 40.0,
        right: rect.right - 16.0,
        bottom: rect.bottom - 12.0,
    };

    match active_id {
        "overview" => draw_overview(r, body, &tabs, state, user_data, fg, sec, accent, settings, opacity),
        "shelf" => draw_shelf(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "clipboard" => draw_clipboard(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "focus" => draw_focus(r, body, state, user_data, fg, sec, accent, settings, opacity),
        "system" => draw_system(r, body, state, user_data, fg, sec, accent, settings, opacity),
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
        r.brush(accent, if active { 0.72 * opacity } else { 0.38 * opacity }),
        r.text_format(&settings.font_family, 10.5, true, 1),
        r.brush(fg, opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 7.0, radiusY: 7.0 };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        r.draw_text(label, rc, &fmt, &tbr);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_overview(
    r: &mut IslandRenderer,
    body: D2D_RECT_F,
    tabs: &[&'static str],
    state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    if state.show_overview_alerts {
        draw_notification_inbox(r, body, state, user_data, fg, sec, accent, settings, opacity);
        return;
    }

    // Identity strip: Circular Avatar + Vertically Centered User Name + Alerts + Control Center
    let strip = D2D_RECT_F {
        left: body.left,
        top: body.top,
        right: body.right,
        bottom: body.top + 42.0,
    };
    if let (Ok(bg), Ok(bd)) = (
        r.brush(accent, 0.11 * opacity),
        r.brush(accent, 0.28 * opacity),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect: strip, radiusX: 10.0, radiusY: 10.0 };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
    }

    r.draw_avatar_circle(
        strip.left + 22.0,
        (strip.top + strip.bottom) * 0.5,
        14.0,
        settings,
        accent,
        fg,
        opacity,
    );

    if let (Ok(fmt), Ok(fg_br)) = (
        r.text_format(&settings.font_family, 14.5 * settings.text_scale, true, 1),
        r.brush(fg, opacity),
    ) {
        r.draw_text(
            &settings.display_name,
            D2D_RECT_F {
                left: strip.left + 44.0,
                top: strip.top,
                right: strip.right - 188.0,
                bottom: strip.bottom,
            },
            &fmt,
            &fg_br,
        );
    }

    let alert_lbl = format!("Alerts ({})", user_data.notifications.len());
    draw_btn(
        r,
        D2D_RECT_F { left: strip.right - 182.0, top: strip.top + 8.0, right: strip.right - 110.0, bottom: strip.bottom - 8.0 },
        &alert_lbl,
        HitAction::ToggleOverviewAlerts,
        !user_data.notifications.is_empty(),
        fg,
        accent,
        settings,
        opacity,
    );

    draw_btn(
        r,
        D2D_RECT_F { left: strip.right - 104.0, top: strip.top + 8.0, right: strip.right - 8.0, bottom: strip.bottom - 8.0 },
        "Control Center",
        HitAction::OpenControl,
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    // 3 clickable summary tiles: Shelf | Focus | Wi-Fi & Speed
    let cw = (body.right - body.left - 14.0) / 3.0;
    let total_kb: u64 = user_data.shelf_items.iter().map(|s| s.size_bytes / 1024).sum();
    let shelf_sub = if total_kb >= 1024 {
        format!("{:.1} MB saved", total_kb as f32 / 1024.0)
    } else {
        format!("{} KB saved", total_kb)
    };
    let timer_label = if state.timer.running {
        let rem = state.timer.remaining_sec.ceil() as u32;
        format!("{:02}:{:02}", rem / 60, rem % 60)
    } else {
        "Ready".to_string()
    };
    let open_tasks = user_data.notes.iter().filter(|n| !n.done).count();
    let spd_val = if state.hardware.net_down_kbps >= 1024.0 {
        format!("↓ {:.1} MB/s", state.hardware.net_down_kbps / 1024.0)
    } else {
        format!("↓ {:.0} KB/s", state.hardware.net_down_kbps)
    };
    let wifi_short = if state.hardware.wifi_ssid.is_empty() {
        format!("↑ {:.0} KB/s", state.hardware.net_up_kbps)
    } else {
        let ss: String = state.hardware.wifi_ssid.chars().take(16).collect();
        format!("↑ {:.0}K · {ss}", state.hardware.net_up_kbps)
    };

    let shelf_idx = tabs.iter().position(|t| *t == "shelf").unwrap_or(0);
    let focus_idx = tabs.iter().position(|t| *t == "focus").unwrap_or(0);
    let sys_idx = tabs.iter().position(|t| *t == "system").unwrap_or(0);

    let tiles = [
        ("SHELF", format!("{} files", user_data.shelf_items.len()), shelf_sub, shelf_idx),
        ("FOCUS", timer_label, format!("{open_tasks} open tasks"), focus_idx),
        ("WI-FI & SPEED", spd_val, wifi_short, sys_idx),
    ];

    for (i, (k, v, s, tab_target)) in tiles.iter().enumerate() {
        let rc = D2D_RECT_F {
            left: body.left + (i as f32) * (cw + 7.0),
            top: body.top + 48.0,
            right: body.left + (i as f32) * (cw + 7.0) + cw,
            bottom: body.top + 104.0,
        };
        r.hit_targets.push(HitTarget { rect: rc, action: HitAction::SelectTab(*tab_target) });
        if let (Ok(bg), Ok(bd)) = (r.brush(fg, 0.05 * opacity), r.brush(sec, 0.16 * opacity)) {
            let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 9.0, radiusY: 9.0 };
            r.render_target.FillRoundedRectangle(&rr, &bg);
            r.render_target.DrawRoundedRectangle(&rr, &bd, 1.0, None);
        }
        if let (Ok(kf), Ok(vf), Ok(sf), Ok(fgb), Ok(secb)) = (
            r.text_format(&settings.font_family, 9.5, true, 0),
            r.text_format(&settings.font_family, 13.0, true, 0),
            r.text_format(&settings.font_family, 10.0, false, 0),
            r.brush(fg, opacity),
            r.brush(sec, opacity),
        ) {
            r.draw_text(k, D2D_RECT_F { left: rc.left + 9.0, top: rc.top + 5.0, right: rc.right - 6.0, bottom: rc.top + 18.0 }, &kf, &secb);
            r.draw_text(v, D2D_RECT_F { left: rc.left + 9.0, top: rc.top + 18.0, right: rc.right - 6.0, bottom: rc.top + 37.0 }, &vf, &fgb);
            r.draw_text(s, D2D_RECT_F { left: rc.left + 9.0, top: rc.top + 37.0, right: rc.right - 6.0, bottom: rc.bottom - 4.0 }, &sf, &secb);
        }
    }

    // Bottom Quick Action Dock + Hidden System Tray Dock
    let row_y = body.top + 111.0;
    if settings.quick_actions_enabled {
        let mut tools: Vec<(&str, u8)> = Vec::new();
        for id in &settings.enabled_quick_tools {
            match id.as_str() {
                "taskmgr" => tools.push(("Task Mgr", 0)),
                "snip" => tools.push(("Snip", 1)),
                "lock" => tools.push(("Lock PC", 2)),
                "display" => tools.push(("Display", 3)),
                _ => {}
            }
        }
        let mut x = body.left;
        for (lbl, cmd) in tools.into_iter().take(4) {
            let bw = 64.0;
            draw_btn(
                r,
                D2D_RECT_F { left: x, top: row_y, right: x + bw, bottom: row_y + 24.0 },
                lbl,
                HitAction::LaunchQuickTool(cmd),
                false,
                fg,
                accent,
                settings,
                opacity,
            );
            x += bw + 5.0;
        }
    }

    if settings.tray_dock_enabled {
        let tray_y = body.top + 140.0;
        if let (Ok(tf), Ok(sbr)) = (
            r.text_format(&settings.font_family, 9.8, true, 0),
            r.brush(sec, opacity),
        ) {
            r.draw_text("TRAY:", D2D_RECT_F { left: body.left, top: tray_y, right: body.left + 38.0, bottom: tray_y + 22.0 }, &tf, &sbr);
        }
        let mut x = body.left + 40.0;
        let mut shown = 0usize;
        for (orig_idx, app) in state.tray_apps.iter().enumerate() {
            let pinned_match = settings.pinned_tray_apps.is_empty()
                || settings.pinned_tray_apps.iter().any(|p| app.name.to_ascii_lowercase().contains(&p.to_ascii_lowercase()));
            if !pinned_match {
                continue;
            }
            let bw = ((app.name.len() as f32) * 6.5 + 18.0).clamp(54.0, 92.0);
            if x + bw > body.right {
                break;
            }
            draw_btn(
                r,
                D2D_RECT_F { left: x, top: tray_y, right: x + bw, bottom: tray_y + 22.0 },
                &app.name,
                HitAction::ActivateTrayApp(orig_idx),
                true,
                fg,
                accent,
                settings,
                opacity,
            );
            x += bw + 5.0;
            shown += 1;
            if shown >= 5 {
                break;
            }
        }
        if shown == 0 {
            if let (Ok(sf), Ok(sbr)) = (
                r.text_format(&settings.font_family, 10.5, false, 0),
                r.brush(sec, opacity),
            ) {
                r.draw_text("Configure tray apps in Control Center", D2D_RECT_F { left: x, top: tray_y, right: body.right, bottom: tray_y + 22.0 }, &sf, &sbr);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_notification_inbox(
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
    if let (Ok(tf), Ok(fgb)) = (
        r.text_format(&settings.font_family, 12.0, true, 0),
        r.brush(fg, opacity),
    ) {
        r.draw_text(
            &format!("Notification Center ({})", user_data.notifications.len()),
            D2D_RECT_F { left: body.left, top: body.top, right: body.left + 190.0, bottom: body.top + 24.0 },
            &tf,
            &fgb,
        );
    }
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 224.0, top: body.top, right: body.right - 196.0, bottom: body.top + 24.0 },
        "Up",
        HitAction::ScrollList(-1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 192.0, top: body.top, right: body.right - 156.0, bottom: body.top + 24.0 },
        "Down",
        HitAction::ScrollList(1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 150.0, top: body.top, right: body.right - 74.0, bottom: body.top + 24.0 },
        "Clear All",
        HitAction::ClearAllNotifs,
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 68.0, top: body.top, right: body.right, bottom: body.top + 24.0 },
        "Back",
        HitAction::ToggleOverviewAlerts,
        true,
        fg,
        accent,
        settings,
        opacity,
    );

    if user_data.notifications.is_empty() {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, false, 1),
            r.brush(sec, opacity),
        ) {
            r.draw_text("No notifications right now", D2D_RECT_F { left: body.left, top: body.top + 36.0, right: body.right, bottom: body.bottom }, &fmt, &secb);
        }
        return;
    }

    let skip = state.notif_scroll.min(user_data.notifications.len().saturating_sub(1));
    for (row, item) in user_data.notifications.iter().skip(skip).take(3).enumerate() {
        let ry = body.top + 32.0 + (row as f32) * 42.0;
        let row_rc = D2D_RECT_F { left: body.left, top: ry, right: body.right - 68.0, bottom: ry + 38.0 };
        if let (Ok(bg), Ok(fmt), Ok(fgb)) = (
            r.brush(fg, 0.05 * opacity),
            r.text_format_wrapped(&settings.font_family, 10.5, false, 0),
            r.brush(fg, opacity),
        ) {
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 },
                &bg,
            );
            let txt = format!("{} - {}: {} ({})", item.app_name, item.title, item.body, item.time_label);
            r.draw_text(&txt, D2D_RECT_F { left: row_rc.left + 8.0, top: row_rc.top + 4.0, right: row_rc.right - 8.0, bottom: row_rc.bottom - 4.0 }, &fmt, &fgb);
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 62.0, top: ry + 6.0, right: body.right, bottom: ry + 32.0 },
            "Dismiss",
            HitAction::DismissNotif(item.id),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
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
        D2D_RECT_F { left: body.left, top: body.top, right: body.left + 58.0, bottom: body.top + 25.0 },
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
        D2D_RECT_F { left: body.left + 64.0, top: body.top, right: body.left + 122.0, bottom: body.top + 25.0 },
        "Temp",
        HitAction::ShelfStack(false),
        state.active_shelf_stack == "Temp",
        fg,
        accent,
        settings,
        opacity,
    );

    let total_kb: u64 = user_data.shelf_items.iter().map(|s| s.size_bytes / 1024).sum();
    let sum = if total_kb >= 1024 {
        format!("{} files ({:.1} MB)", user_data.shelf_items.len(), total_kb as f32 / 1024.0)
    } else {
        format!("{} files ({} KB)", user_data.shelf_items.len(), total_kb)
    };
    if let (Ok(sf), Ok(sbr)) = (
        r.text_format(&settings.font_family, 10.5, false, 0),
        r.brush(sec, opacity),
    ) {
        r.draw_text(&sum, D2D_RECT_F { left: body.left + 130.0, top: body.top, right: body.right - 166.0, bottom: body.top + 25.0 }, &sf, &sbr);
    }

    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 162.0, top: body.top, right: body.right - 134.0, bottom: body.top + 25.0 },
        "Up",
        HitAction::ScrollList(-1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 130.0, top: body.top, right: body.right - 92.0, bottom: body.top + 25.0 },
        "Down",
        HitAction::ScrollList(1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 86.0, top: body.top, right: body.right, bottom: body.top + 25.0 },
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
        .collect();

    if items.is_empty() {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, false, 1),
            r.brush(sec, opacity),
        ) {
            r.draw_text(
                "Drag files to top edge or add files in Control Center -> Workspace",
                D2D_RECT_F { left: body.left, top: body.top + 36.0, right: body.right, bottom: body.bottom },
                &fmt,
                &secb,
            );
        }
        return;
    }

    let skip = state.shelf_scroll.min(items.len().saturating_sub(1));
    for (row, (orig_idx, item)) in items.iter().skip(skip).take(4).enumerate() {
        let ry = body.top + 32.0 + (row as f32) * 32.0;
        let row_rc = D2D_RECT_F { left: body.left, top: ry, right: body.right - 68.0, bottom: ry + 28.0 };
        r.hit_targets.push(HitTarget {
            rect: row_rc,
            action: HitAction::OpenShelfItem(*orig_idx),
        });
        if let (Ok(bg), Ok(fmt), Ok(fgb)) = (
            r.brush(fg, 0.06 * opacity),
            r.text_format(&settings.font_family, 11.2, false, 0),
            r.brush(fg, opacity),
        ) {
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 },
                &bg,
            );
            let kb = (item.size_bytes / 1024).max(1);
            let txt = format!("{}  ({} KB - Open)", item.name, kb);
            r.draw_text(&txt, D2D_RECT_F { left: row_rc.left + 8.0, right: row_rc.right - 8.0, ..row_rc }, &fmt, &fgb);
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 62.0, top: ry, right: body.right, bottom: ry + 28.0 },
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
    state: &SharedState,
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

    if let (Ok(tf), Ok(fgb)) = (
        r.text_format(&settings.font_family, 11.2, true, 0),
        r.brush(fg, opacity),
    ) {
        let lbl = format!("History ({})", user_data.clipboard_items.len());
        r.draw_text(&lbl, D2D_RECT_F { left: body.left, top: body.top, right: body.left + 96.0, bottom: body.top + 25.0 }, &tf, &fgb);
    }

    let inc_lbl = if state.clipboard_include_pinned { "[x] Inc Pinned" } else { "[ ] Inc Pinned" };
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 228.0, top: body.top, right: body.right - 134.0, bottom: body.top + 25.0 },
        inc_lbl,
        HitAction::ToggleClearIncludePinned,
        state.clipboard_include_pinned,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 128.0, top: body.top, right: body.right - 72.0, bottom: body.top + 25.0 },
        "Clear",
        HitAction::ClearClipboard,
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 66.0, top: body.top, right: body.right - 36.0, bottom: body.top + 25.0 },
        "Up",
        HitAction::ScrollList(-1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 32.0, top: body.top, right: body.right, bottom: body.top + 25.0 },
        "Dn",
        HitAction::ScrollList(1),
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    if user_data.clipboard_items.is_empty() {
        if let (Ok(fmt), Ok(secb)) = (
            r.text_format(&settings.font_family, 12.0, false, 1),
            r.brush(sec, opacity),
        ) {
            r.draw_text("Copied text, links, and images appear here", D2D_RECT_F { left: body.left, top: body.top + 32.0, right: body.right, bottom: body.bottom }, &fmt, &secb);
        }
        return;
    }

    let total = user_data.clipboard_items.len();
    let skip = state.clip_scroll.min(total.saturating_sub(1));
    for (row, item) in user_data.clipboard_items.iter().skip(skip).take(3).enumerate() {
        let ry = body.top + 32.0 + (row as f32) * 43.0;
        let row_rc = D2D_RECT_F { left: body.left, top: ry, right: body.right - 106.0, bottom: ry + 39.0 };
        r.hit_targets.push(HitTarget {
            rect: row_rc,
            action: HitAction::CopyClip(item.id),
        });
        if let (Ok(bg), Ok(fmt), Ok(fgb)) = (
            r.brush(fg, 0.05 * opacity),
            r.text_format_wrapped(&settings.font_family, 10.6, false, 0),
            r.brush(fg, opacity),
        ) {
            r.render_target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 },
                &bg,
            );
            let preview: String = item.text.chars().take(130).collect();
            let line = format!("[{}] {}", item.kind, preview);
            r.draw_text(&line, D2D_RECT_F { left: row_rc.left + 8.0, top: row_rc.top + 4.0, right: row_rc.right - 8.0, bottom: row_rc.bottom - 4.0 }, &fmt, &fgb);
        }
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 100.0, top: ry + 6.0, right: body.right - 52.0, bottom: ry + 32.0 },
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
            D2D_RECT_F { left: body.right - 48.0, top: ry + 6.0, right: body.right, bottom: ry + 32.0 },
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
    let left_w = (body.right - body.left) * 0.46;
    let bw = (left_w - 8.0) / 3.0;
    for (i, (secs, lbl)) in presets.iter().enumerate() {
        draw_btn(
            r,
            D2D_RECT_F {
                left: body.left + (i as f32) * (bw + 4.0),
                top: body.top + 4.0,
                right: body.left + (i as f32) * (bw + 4.0) + bw,
                bottom: body.top + 34.0,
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
        r.text_format(&settings.font_family, 10.6, false, 0),
        r.brush(sec, opacity),
    ) {
        r.draw_text(
            "Pick a preset to start timer",
            D2D_RECT_F { left: body.left, top: body.top + 38.0, right: body.left + left_w, bottom: body.top + 56.0 },
            &fmt,
            &secb,
        );
    }

    // Upcoming Reminders & Calendar .ics Events (bottom left)
    let upcoming_y = body.top + 84.0;
    if let (Ok(rf), Ok(secb), Ok(fgb), Ok(accb)) = (
        r.text_format(&settings.font_family, 10.2, false, 0),
        r.brush(sec, opacity),
        r.brush(fg, opacity),
        r.brush(accent, opacity),
    ) {
        let active_rem: Vec<_> = user_data.reminders.iter().filter(|x| !x.completed).collect();
        if let Some(rem) = active_rem.first() {
            let rem_rc = D2D_RECT_F { left: body.left, top: upcoming_y, right: body.left + left_w, bottom: upcoming_y + 20.0 };
            r.hit_targets.push(HitTarget { rect: rem_rc, action: HitAction::ToggleReminder(rem.id) });
            r.draw_text(&format!("Rem: {} ({})", rem.text, rem.due_label), rem_rc, &rf, &accb);
        } else if !user_data.scratch_notes.is_empty() {
            r.draw_text(&format!("Notes: {}", user_data.scratch_notes[0].title), D2D_RECT_F { left: body.left, top: upcoming_y, right: body.left + left_w, bottom: upcoming_y + 20.0 }, &rf, &fgb);
        } else {
            r.draw_text("No reminders · Add in Hub", D2D_RECT_F { left: body.left, top: upcoming_y, right: body.left + left_w, bottom: upcoming_y + 20.0 }, &rf, &secb);
        }
        if settings.calendar_enabled {
            let cal_txt = if let Some(ev) = user_data.calendar_events.first() {
                format!("Cal: {} · {}", ev.time_label, ev.summary)
            } else {
                "Cal: Sync .ics in Hub".to_string()
            };
            r.draw_text(&cal_txt, D2D_RECT_F { left: body.left, top: upcoming_y + 22.0, right: body.left + left_w, bottom: upcoming_y + 42.0 }, &rf, &fgb);
        }
    }

    // Checklist / Notes column on right (scrollable)
    let rx = body.left + left_w + 14.0;
    let done_cnt = user_data.notes.iter().filter(|n| n.done).count();
    if let (Ok(hf), Ok(nf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 11.0, true, 0),
        r.text_format(&settings.font_family, 11.0, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text(
            &format!("Checklist ({done_cnt}/{})", user_data.notes.len()),
            D2D_RECT_F { left: rx, top: body.top + 2.0, right: body.right - 66.0, bottom: body.top + 22.0 },
            &hf,
            &secb,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 62.0, top: body.top + 2.0, right: body.right - 32.0, bottom: body.top + 22.0 },
            "Up",
            HitAction::ScrollList(-1),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.right - 28.0, top: body.top + 2.0, right: body.right, bottom: body.top + 22.0 },
            "Dn",
            HitAction::ScrollList(1),
            false,
            fg,
            accent,
            settings,
            opacity,
        );

        if user_data.notes.is_empty() {
            r.draw_text("Add tasks in Control Center -> Workspace", D2D_RECT_F { left: rx, top: body.top + 32.0, right: body.right, bottom: body.top + 54.0 }, &nf, &secb);
        } else {
            let skip = state.focus_scroll.min(user_data.notes.len().saturating_sub(1));
            for (i, note) in user_data.notes.iter().skip(skip).take(5).enumerate() {
                let ny = body.top + 28.0 + (i as f32) * 25.0;
                let nrc = D2D_RECT_F { left: rx, top: ny, right: body.right, bottom: ny + 22.0 };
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
    let top_offset = if settings.quick_controls_enabled {
        let qbw = (body.right - body.left - 24.0) / 5.0;
        let qy = body.top;
        draw_btn(
            r,
            D2D_RECT_F { left: body.left, top: qy, right: body.left + qbw, bottom: qy + 24.0 },
            if state.wifi_radio_on { "Wi-Fi On" } else { "Wi-Fi Off" },
            HitAction::ToggleWifiRadio,
            state.wifi_radio_on,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + (qbw + 6.0), top: qy, right: body.left + qbw * 2.0 + 6.0, bottom: qy + 24.0 },
            if state.bluetooth_radio_on { "BT On" } else { "BT Off" },
            HitAction::ToggleBluetoothRadio,
            state.bluetooth_radio_on,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + (qbw + 6.0) * 2.0, top: qy, right: body.left + qbw * 3.0 + 12.0, bottom: qy + 24.0 },
            if state.night_light_on { "Night On" } else { "Night Off" },
            HitAction::ToggleNightLight,
            state.night_light_on,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + (qbw + 6.0) * 3.0, top: qy, right: body.left + qbw * 4.0 + 18.0, bottom: qy + 24.0 },
            &format!("Bri {}%", state.brightness.level),
            HitAction::BrightnessStep(15),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
        draw_btn(
            r,
            D2D_RECT_F { left: body.left + (qbw + 6.0) * 4.0, top: qy, right: body.right, bottom: qy + 24.0 },
            &format!("Vol {}%", (state.volume.level * 100.0).round() as u8),
            HitAction::MediaVolDelta(0.1),
            false,
            fg,
            accent,
            settings,
            opacity,
        );
        28.0
    } else {
        0.0
    };

    let left_w = (body.right - body.left) * 0.54;
    let spark_rc = D2D_RECT_F { left: body.left, top: body.top + 2.0 + top_offset, right: body.left + left_w, bottom: body.top + 44.0 + top_offset };
    if let (Ok(bg), Ok(lbr), Ok(tf), Ok(fgb)) = (
        r.brush(fg, 0.04 * opacity),
        r.brush(accent, opacity),
        r.text_format(&settings.font_family, 10.6, true, 0),
        r.brush(fg, opacity),
    ) {
        r.render_target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: spark_rc, radiusX: 8.0, radiusY: 8.0 },
            &bg,
        );
        let cpu_txt = format!("CPU {:.0}%   RAM {:.0}%", state.hardware.cpu_percent, state.hardware.ram_percent);
        r.draw_text(&cpu_txt, D2D_RECT_F { left: spark_rc.left + 8.0, top: spark_rc.top + 2.0, right: spark_rc.right - 8.0, bottom: spark_rc.top + 18.0 }, &tf, &fgb);

        let pts = &state.hardware.cpu_history;
        if pts.len() >= 2 {
            let step_x = (spark_rc.right - spark_rc.left - 16.0) / ((pts.len() - 1) as f32);
            for w in 0..pts.len() - 1 {
                let x1 = spark_rc.left + 8.0 + (w as f32) * step_x;
                let y1 = spark_rc.bottom - 4.0 - (pts[w].clamp(0.0, 100.0) / 100.0) * 18.0;
                let x2 = spark_rc.left + 8.0 + ((w + 1) as f32) * step_x;
                let y2 = spark_rc.bottom - 4.0 - (pts[w + 1].clamp(0.0, 100.0) / 100.0) * 18.0;
                r.render_target.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x2, y: y2 }, &lbr, 1.8, None);
            }
        }
    }

    if let (Ok(sf), Ok(wf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 10.4, true, 0),
        r.text_format(&settings.font_family, 10.2, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        let down = if state.hardware.net_down_kbps >= 1024.0 {
            format!("{:.1} MB/s", state.hardware.net_down_kbps / 1024.0)
        } else {
            format!("{:.0} KB/s", state.hardware.net_down_kbps)
        };
        let up = if state.hardware.net_up_kbps >= 1024.0 {
            format!("{:.1} MB/s", state.hardware.net_up_kbps / 1024.0)
        } else {
            format!("{:.0} KB/s", state.hardware.net_up_kbps)
        };
        let ssid = if state.hardware.wifi_ssid.is_empty() {
            "Network".to_string()
        } else {
            format!("{} ({}%)", state.hardware.wifi_ssid, state.hardware.wifi_signal)
        };
        r.draw_text(&format!("Wi-Fi: {ssid}"), D2D_RECT_F { left: body.left, top: body.top + 48.0 + top_offset, right: body.left + left_w, bottom: body.top + 66.0 + top_offset }, &sf, &fgb);
        r.draw_text(&format!("Down {down}   Up {up}"), D2D_RECT_F { left: body.left, top: body.top + 65.0 + top_offset, right: body.left + left_w, bottom: body.top + 83.0 + top_offset }, &wf, &secb);
    }

    draw_btn(
        r,
        D2D_RECT_F { left: body.left, top: body.top + 86.0 + top_offset, right: body.left + 110.0, bottom: body.top + 110.0 + top_offset },
        "Task Manager",
        HitAction::LaunchQuickTool(0),
        false,
        fg,
        accent,
        settings,
        opacity,
    );
    draw_btn(
        r,
        D2D_RECT_F { left: body.left + 116.0, top: body.top + 86.0 + top_offset, right: body.left + left_w, bottom: body.top + 110.0 + top_offset },
        "Wi-Fi Settings",
        HitAction::LaunchQuickTool(4),
        false,
        fg,
        accent,
        settings,
        opacity,
    );

    // App screen time top 3 on right
    let rx = body.left + left_w + 14.0;
    let mut apps: Vec<(&String, &u64)> = user_data.screen_time.today_seconds.iter().collect();
    apps.sort_by(|a, b| b.1.cmp(a.1));
    if let (Ok(hf), Ok(sf), Ok(fgb), Ok(secb)) = (
        r.text_format(&settings.font_family, 10.6, true, 0),
        r.text_format(&settings.font_family, 10.2, false, 0),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
    ) {
        r.draw_text("App Screen Time", D2D_RECT_F { left: rx, top: body.top + top_offset, right: body.right, bottom: body.top + 18.0 + top_offset }, &hf, &secb);
        if apps.is_empty() {
            r.draw_text("Tracking active windows...", D2D_RECT_F { left: rx, top: body.top + 20.0 + top_offset, right: body.right, bottom: body.top + 38.0 + top_offset }, &sf, &secb);
        } else {
            for (i, (app, secs)) in apps.iter().take(3).enumerate() {
                let ay = body.top + 19.0 + top_offset + (i as f32) * 20.0;
                let mins = *secs / 60;
                let line = if mins >= 60 {
                    format!("{app}: {}h {:02}m", mins / 60, mins % 60)
                } else {
                    format!("{app}: {mins}m")
                };
                r.draw_text(&line, D2D_RECT_F { left: rx, top: ay, right: body.right, bottom: ay + 18.0 }, &sf, &fgb);
            }
        }
        if state.bluetooth.connected {
            let bt = format!("BT: {} ({}%)", state.bluetooth.device_name, state.bluetooth.battery_percent.unwrap_or(100));
            r.draw_text(&bt, D2D_RECT_F { left: rx, top: body.top + 88.0 + top_offset, right: body.right, bottom: body.bottom }, &sf, &secb);
        }
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_command_bar(
    r: &mut IslandRenderer,
    rect: D2D_RECT_F,
    state: &SharedState,
    user_data: &LumoraUserData,
    fg: RgbaColor,
    sec: RgbaColor,
    accent: RgbaColor,
    settings: &Settings,
    opacity: f32,
) {
    let body = D2D_RECT_F {
        left: rect.left + 18.0,
        top: rect.top + 14.0,
        right: rect.right - 18.0,
        bottom: rect.bottom - 12.0,
    };
    let box_rc = D2D_RECT_F { left: body.left, top: body.top, right: body.right - 70.0, bottom: body.top + 34.0 };
    if let (Ok(bg), Ok(bd)) = (r.brush(fg, 0.08 * opacity), r.brush(accent, 0.55 * opacity)) {
        let rr = D2D1_ROUNDED_RECT { rect: box_rc, radiusX: 9.0, radiusY: 9.0 };
        r.render_target.FillRoundedRectangle(&rr, &bg);
        r.render_target.DrawRoundedRectangle(&rr, &bd, 1.2, None);
    }
    if let (Ok(qf), Ok(of), Ok(subf), Ok(fgb), Ok(secb), Ok(accb)) = (
        r.text_format(&settings.font_family, 13.0, true, 0),
        r.text_format(&settings.font_family, 10.8, false, 0),
        r.text_format(&settings.font_family, 10.0, false, 2),
        r.brush(fg, opacity),
        r.brush(sec, opacity),
        r.brush(accent, opacity),
    ) {
        let prompt = if state.command_bar.query.is_empty() {
            "Search apps, settings, files or math (=1450*0.18) · Top 10 recent"
        } else {
            &state.command_bar.query
        };
        r.draw_text(
            prompt,
            D2D_RECT_F { left: box_rc.left + 12.0, top: box_rc.top, right: box_rc.right - 10.0, bottom: box_rc.bottom },
            &qf,
            if state.command_bar.query.is_empty() { &secb } else { &fgb },
        );

        if state.command_bar.query.starts_with('=') {
            r.draw_text(
                &state.command_bar.output,
                D2D_RECT_F { left: body.left + 6.0, top: body.top + 46.0, right: body.right, bottom: body.top + 74.0 },
                &qf,
                &accb,
            );
        } else {
            let items = crate::launcher::query_launcher(&state.command_bar.query, user_data);
            let cols = 2usize;
            let col_w = (body.right - body.left - 8.0) / (cols as f32);
            for (i, item) in items.iter().take(10).enumerate() {
                let row = i / cols;
                let col = i % cols;
                let rx = body.left + (col as f32) * (col_w + 8.0);
                let ry = body.top + 42.0 + (row as f32) * 28.0;
                let irc = D2D_RECT_F { left: rx, top: ry, right: rx + col_w, bottom: ry + 24.0 };
                r.hit_targets.push(HitTarget {
                    rect: irc,
                    action: HitAction::LauncherRun(i),
                });
                if let Ok(row_bg) = r.brush(fg, if i == 0 { 0.12 } else { 0.06 } * opacity) {
                    r.render_target.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: irc, radiusX: 7.0, radiusY: 7.0 },
                        &row_bg,
                    );
                }
                r.draw_text(
                    &item.label,
                    D2D_RECT_F { left: irc.left + 8.0, right: irc.right - 68.0, ..irc },
                    &of,
                    &fgb,
                );
                r.draw_text(
                    item.kind,
                    D2D_RECT_F { left: irc.right - 66.0, right: irc.right - 8.0, ..irc },
                    &subf,
                    &secb,
                );
            }
        }
    }
    draw_btn(
        r,
        D2D_RECT_F { left: body.right - 62.0, top: body.top + 2.0, right: body.right, bottom: body.top + 32.0 },
        "Esc",
        HitAction::CloseCommandBar,
        false,
        fg,
        accent,
        settings,
        opacity,
    );
}
