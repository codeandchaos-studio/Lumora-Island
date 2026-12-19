use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;

use crate::{Action, ControlState, ControlUi, EditingField, HitBox, c};

unsafe fn draw_input_box(
    ui: &ControlUi,
    st: &mut ControlState,
    rect: D2D_RECT_F,
    active: bool,
    draft: &str,
    placeholder: &str,
    focus_action: Action,
) {
    st.hits.push(HitBox { rect, action: focus_action });
    if let (Ok(bg), Ok(bd)) = (
        ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, if active { 0.09 } else { 0.05 }), None),
        ui.rt.CreateSolidColorBrush(&c(if active { 0x38BDF8 } else { 0xFFFFFF }, if active { 0.80 } else { 0.14 }), None),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect, radiusX: 10.0, radiusY: 10.0 };
        ui.rt.FillRoundedRectangle(&rr, &bg);
        ui.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.3 } else { 0.9 }, None);
    }
    let label = if draft.is_empty() && !active {
        placeholder.to_string()
    } else if active {
        format!("{draft}|")
    } else {
        draft.to_string()
    };
    let col = if draft.is_empty() && !active { c(0x94A3B8, 0.85) } else { c(0xF8FAFC, 1.0) };
    ui.draw_text("Segoe UI Variable Text", &label, D2D_RECT_F { left: rect.left + 12.0, right: rect.right - 12.0, ..rect }, 12.2, 0, 0, col);
}

pub unsafe fn draw_workspace_tab(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    // 1. Focus Checklist Card (Synced with Notch Focus Tab)
    let notes = st.user_data.notes.clone();
    let vis_notes = notes.len().min(5);
    let note_card_h = 112.0 + (vis_notes.max(1) as f32) * 34.0;
    let c_focus = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + note_card_h };
    ui.draw_card(c_focus, "Focus Checklist (Synced Live with Notch Focus Tab)");

    let input_rc = D2D_RECT_F { left: cx + 18.0, top: y + 44.0, right: cx + cw - 150.0, bottom: y + 78.0 };
    draw_input_box(
        ui,
        st,
        input_rc,
        st.editing == EditingField::Task,
        &st.task_draft.clone(),
        "Click here and type a task (e.g. Finish release review)...",
        Action::FocusTaskInput,
    );

    let add_rc = D2D_RECT_F { left: cx + cw - 138.0, top: y + 44.0, right: cx + cw - 18.0, bottom: y + 78.0 };
    let h_add = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_rc, action: Action::AddTask });
    ui.draw_btn(add_rc, "Add Task", true, h_add);

    if notes.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No tasks yet. Type one above and press Add Task.", D2D_RECT_F { left: cx + 18.0, top: y + 92.0, right: cx + cw - 18.0, bottom: y + 122.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, note) in notes.iter().take(5).enumerate() {
            let ry = y + 90.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 102.0, bottom: ry + 28.0 };
            st.hits.push(HitBox { rect: row_rc, action: Action::ToggleTask(note.id) });
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            let mark = if note.done { "[x]" } else { "[ ]" };
            let tcol = if note.done { c(0x64748B, 1.0) } else { c(0xF1F5F9, 1.0) };
            ui.draw_text("Segoe UI Variable Text", &format!("{mark}  {}", note.text), D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 12.0, 1, 0, tcol);

            let del_rc = D2D_RECT_F { left: cx + cw - 94.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_del = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: del_rc, action: Action::DeleteTask(note.id) });
            ui.draw_btn(del_rc, "Delete", false, h_del);
        }
    }
    y += note_card_h + 16.0;

    // 2. Clipboard Manager Card
    let clips = st.user_data.clipboard_items.clone();
    let vis_clips = clips.len().min(6);
    let clip_h = 98.0 + (vis_clips.max(1) as f32) * 34.0;
    let c_clip = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + clip_h };
    ui.draw_card(c_clip, &format!("Clipboard History ({})", clips.len()));

    let inc_rc = D2D_RECT_F { left: cx + cw - 246.0, top: y + 12.0, right: cx + cw - 120.0, bottom: y + 38.0 };
    let h_inc = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: inc_rc, action: Action::ToggleClearPinned });
    let inc_lbl = if st.clear_include_pinned { "[x] Inc Pinned" } else { "[ ] Inc Pinned" };
    ui.draw_btn(inc_rc, inc_lbl, st.clear_include_pinned, h_inc);

    let clr_rc = D2D_RECT_F { left: cx + cw - 112.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_clr = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: clr_rc, action: Action::ClearControlClipboard });
    ui.draw_btn(clr_rc, "Clear", false, h_clr);

    if clips.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "Copied text, links, and images appear here.", D2D_RECT_F { left: cx + 18.0, top: y + 54.0, right: cx + cw - 18.0, bottom: y + 86.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, item) in clips.iter().take(6).enumerate() {
            let ry = y + 50.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 160.0, bottom: ry + 28.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            let preview: String = item.text.chars().take(72).collect();
            ui.draw_text("Segoe UI Variable Text", &format!("[{}] {}", item.kind, preview), D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 11.5, 0, 0, c(0xE2E8F0, 1.0));

            let pin_rc = D2D_RECT_F { left: cx + cw - 152.0, top: ry, right: cx + cw - 86.0, bottom: ry + 28.0 };
            let h_pin = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: pin_rc, action: Action::PinControlClip(item.id) });
            ui.draw_btn(pin_rc, if item.pinned { "Pinned" } else { "Pin" }, item.pinned, h_pin);

            let cpy_rc = D2D_RECT_F { left: cx + cw - 80.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_cpy = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: cpy_rc, action: Action::CopyControlClip(item.id) });
            ui.draw_btn(cpy_rc, "Copy", false, h_cpy);
        }
    }
    y += clip_h + 16.0;

    // 3. File Shelf Browser Card
    let shelf = st.user_data.shelf_items.clone();
    let vis_shelf = shelf.len().min(5);
    let shelf_h = 98.0 + (vis_shelf.max(1) as f32) * 34.0;
    let c_shelf = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + shelf_h };
    let total_kb: u64 = shelf.iter().map(|f| f.size_bytes / 1024).sum();
    ui.draw_card(c_shelf, &format!("File Shelf ({} files - {} KB saved)", shelf.len(), total_kb));

    let add_f_rc = D2D_RECT_F { left: cx + cw - 234.0, top: y + 12.0, right: cx + cw - 130.0, bottom: y + 38.0 };
    let h_af = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_f_rc, action: Action::AddControlShelfFile });
    ui.draw_btn(add_f_rc, "Add File...", true, h_af);

    let fld_rc = D2D_RECT_F { left: cx + cw - 122.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_fl = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: fld_rc, action: Action::OpenShelfFolder });
    ui.draw_btn(fld_rc, "Open Folder", false, h_fl);

    if shelf.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "Drag files to the top bezel or click Add File above.", D2D_RECT_F { left: cx + 18.0, top: y + 54.0, right: cx + cw - 18.0, bottom: y + 86.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, item) in shelf.iter().take(5).enumerate() {
            let ry = y + 50.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 160.0, bottom: ry + 28.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            let kb = (item.size_bytes / 1024).max(1);
            ui.draw_text("Segoe UI Variable Text", &format!("{}  ({} KB - {})", item.name, kb, item.stack), D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 11.8, 1, 0, c(0xE2E8F0, 1.0));

            let op_rc = D2D_RECT_F { left: cx + cw - 152.0, top: ry, right: cx + cw - 92.0, bottom: ry + 28.0 };
            let h_op = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: op_rc, action: Action::OpenControlShelfItem(i) });
            ui.draw_btn(op_rc, "Open", false, h_op);

            let rm_rc = D2D_RECT_F { left: cx + cw - 86.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_rm = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: rm_rc, action: Action::RemoveControlShelfItem(i) });
            ui.draw_btn(rm_rc, "Remove", false, h_rm);
        }
    }

    y += shelf_h + 16.0;

    // 4. Smart Reminders (Natural Language) Card
    let rems = st.user_data.reminders.clone();
    let vis_rems = rems.len().min(5);
    let rem_h = 112.0 + (vis_rems.max(1) as f32) * 34.0;
    let c_rem = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + rem_h };
    ui.draw_card(c_rem, "Smart Reminders (Natural Language Time Parser)");

    let rem_rc = D2D_RECT_F { left: cx + 18.0, top: y + 44.0, right: cx + cw - 158.0, bottom: y + 78.0 };
    draw_input_box(
        ui,
        st,
        rem_rc,
        st.editing == EditingField::Reminder,
        &st.rem_draft.clone(),
        "Try: call mom at 6 pm  or  standup tomorrow at 9:30 am...",
        Action::FocusReminderInput,
    );
    let add_rem_rc = D2D_RECT_F { left: cx + cw - 146.0, top: y + 44.0, right: cx + cw - 18.0, bottom: y + 78.0 };
    let h_ar = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_rem_rc, action: Action::AddReminder });
    ui.draw_btn(add_rem_rc, "Add Reminder", true, h_ar);

    if rems.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No reminders scheduled. Times like '6 pm' or 'in 20m' are detected automatically.", D2D_RECT_F { left: cx + 18.0, top: y + 92.0, right: cx + cw - 18.0, bottom: y + 122.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, rem) in rems.iter().take(5).enumerate() {
            let ry = y + 90.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 102.0, bottom: ry + 28.0 };
            st.hits.push(HitBox { rect: row_rc, action: Action::ToggleReminder(rem.id) });
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            let mark = if rem.completed { "[x]" } else { "[ ]" };
            let tcol = if rem.completed { c(0x64748B, 1.0) } else { c(0xF1F5F9, 1.0) };
            let line = if rem.due_label.is_empty() {
                format!("{mark}  {}", rem.text)
            } else {
                format!("{mark}  {}   ({})", rem.text, rem.due_label)
            };
            ui.draw_text("Segoe UI Variable Text", &line, D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 12.0, 1, 0, tcol);

            let del_rc = D2D_RECT_F { left: cx + cw - 94.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_del = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: del_rc, action: Action::DeleteReminder(rem.id) });
            ui.draw_btn(del_rc, "Delete", false, h_del);
        }
    }
    y += rem_h + 16.0;

    // 5. Auto-Saved Quick Notes Card
    let qnotes = st.user_data.scratch_notes.clone();
    let vis_qn = qnotes.len().min(4);
    let qn_h = 112.0 + (vis_qn.max(1) as f32) * 34.0;
    let c_qn = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + qn_h };
    ui.draw_card(c_qn, "Quick Notes (Auto-Saved & Ready in Notch)");

    let qn_rc = D2D_RECT_F { left: cx + 18.0, top: y + 44.0, right: cx + cw - 150.0, bottom: y + 78.0 };
    draw_input_box(
        ui,
        st,
        qn_rc,
        st.editing == EditingField::QuickNote,
        &st.note_draft.clone(),
        "Jot a quick note, snippet, or scratch thought...",
        Action::FocusQuickNoteInput,
    );
    let add_qn_rc = D2D_RECT_F { left: cx + cw - 138.0, top: y + 44.0, right: cx + cw - 18.0, bottom: y + 78.0 };
    let h_aqn = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_qn_rc, action: Action::AddQuickNote });
    ui.draw_btn(add_qn_rc, "Save Note", true, h_aqn);

    if qnotes.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No quick notes saved yet.", D2D_RECT_F { left: cx + 18.0, top: y + 92.0, right: cx + cw - 18.0, bottom: y + 122.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, qn) in qnotes.iter().take(4).enumerate() {
            let ry = y + 90.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 102.0, bottom: ry + 28.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            ui.draw_text("Segoe UI Variable Text", &qn.body, D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 12.0, 0, 0, c(0xE2E8F0, 1.0));

            let del_rc = D2D_RECT_F { left: cx + cw - 94.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_del = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: del_rc, action: Action::DeleteQuickNote(qn.id) });
            ui.draw_btn(del_rc, "Delete", false, h_del);
        }
    }
    y += qn_h + 16.0;

    // 6. Private Calendar (.ics Feed) Card
    let events = st.user_data.calendar_events.clone();
    let vis_ev = events.len().min(4);
    let cal_h = 166.0 + (vis_ev.max(1) as f32) * 34.0;
    let c_cal = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + cal_h };
    ui.draw_card(c_cal, "Private Calendar (.ics Feed)");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Enable .ics Calendar Agenda", "Fetch upcoming events directly from a local read-only .ics URL", st.settings.calendar_enabled, "calendar_enabled");

    let ics_rc = D2D_RECT_F { left: cx + 18.0, top: y + 90.0, right: cx + cw - 150.0, bottom: y + 124.0 };
    draw_input_box(
        ui,
        st,
        ics_rc,
        st.editing == EditingField::CalendarUrl,
        &st.ics_draft.clone(),
        "https://calendar.google.com/calendar/ical/.../basic.ics",
        Action::FocusCalendarUrlInput,
    );
    let sync_rc = D2D_RECT_F { left: cx + cw - 138.0, top: y + 90.0, right: cx + cw - 18.0, bottom: y + 124.0 };
    let h_sy = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: sync_rc, action: Action::SyncCalendarIcs });
    ui.draw_btn(sync_rc, "Save & Sync", true, h_sy);

    let cal_hint = if !st.ics_status.is_empty() {
        st.ics_status.clone()
    } else if events.is_empty() {
        "Paste your private iCal / Outlook / Google .ics link above and press Save & Sync.".to_string()
    } else {
        format!("Showing {} upcoming calendar event(s):", events.len().min(4))
    };
    ui.draw_text("Segoe UI Variable Text", &cal_hint, D2D_RECT_F { left: cx + 18.0, top: y + 130.0, right: cx + cw - 18.0, bottom: y + 150.0 }, 11.5, 0, 0, c(0x7DD3FC, 0.95));

    for (i, ev) in events.iter().take(4).enumerate() {
        let ry = y + 156.0 + (i as f32) * 34.0;
        let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
        if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
            ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
        }
        let line = if ev.location.is_empty() {
            format!("{}  -  {}", ev.time_label, ev.summary)
        } else {
            format!("{}  -  {} ({})", ev.time_label, ev.summary, ev.location)
        };
        ui.draw_text("Segoe UI Variable Text", &line, D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 10.0, ..row_rc }, 11.8, 0, 0, c(0xE2E8F0, 1.0));
    }

    y += cal_h + 16.0;

    // 7. Window Layouts & Offline Prayer Times
    y = draw_window_layouts_card(ui, st, cx, y, cw);

    // 8. Offline Prayer Times & Sun Arc Card
    let c_pr = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 164.0 };
    ui.draw_card(c_pr, "Offline Prayer Times & Solar Sun Arc");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Enable Prayer Tab Inside Island", "Offline countdown & horizon sun arc across cities", st.settings.prayer_enabled, "prayer_enabled");
    let cities = ["London", "New York", "Dubai", "Istanbul", "Cairo", "Kuala Lumpur"];
    let bw = (cw - 36.0 - 30.0) / 6.0;
    for (i, &city) in cities.iter().enumerate() {
        let rc = D2D_RECT_F { left: cx + 18.0 + (i as f32) * (bw + 6.0), top: y + 96.0, right: cx + 18.0 + (i as f32) * (bw + 6.0) + bw, bottom: y + 128.0 };
        let act = st.settings.prayer_city.eq_ignore_ascii_case(city);
        let hov = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::SelectPrayerCity(i) });
        ui.draw_btn(rc, city, act, hov);
    }

    y + 180.0
}

pub unsafe fn draw_notifications_tab(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    let s = &st.settings;
    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 148.0 };
    ui.draw_card(c1, "Built-In Notch Notification Center");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 42.0, cw - 36.0, "Show Windows Notifications in Notch", "Enlarge notch smoothly when new alerts arrive", s.notifications, "notifications");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 90.0, cw - 36.0, "Respect Do Not Disturb", "Pause toast popups during Windows Focus Assist", s.notification_respect_dnd, "notification_respect_dnd");
    y += 164.0;

    let notifs = st.user_data.notifications.clone();
    let vis = notifs.len().min(8);
    let c2_h = 98.0 + (vis.max(1) as f32) * 38.0;
    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + c2_h };
    ui.draw_card(c2, &format!("Notification History ({})", notifs.len()));

    let tst_rc = D2D_RECT_F { left: cx + cw - 252.0, top: y + 12.0, right: cx + cw - 116.0, bottom: y + 38.0 };
    let h_t = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: tst_rc, action: Action::SendTestNotification });
    ui.draw_btn(tst_rc, "Test Popup", true, h_t);

    let clr_rc = D2D_RECT_F { left: cx + cw - 108.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_c = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: clr_rc, action: Action::ClearControlNotifs });
    ui.draw_btn(clr_rc, "Clear All", false, h_c);

    if notifs.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "Incoming Windows alerts will appear here and in Notch -> Alerts.", D2D_RECT_F { left: cx + 18.0, top: y + 54.0, right: cx + cw - 18.0, bottom: y + 88.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, n) in notifs.iter().take(8).enumerate() {
            let ry = y + 50.0 + (i as f32) * 38.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 98.0, bottom: ry + 32.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            let line = format!("{} - {}: {} ({})", n.app_name, n.title, n.body, n.time_label);
            ui.draw_text("Segoe UI Variable Text", &line, D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 11.8, 0, 0, c(0xE2E8F0, 1.0));

            let dis_rc = D2D_RECT_F { left: cx + cw - 90.0, top: ry + 2.0, right: cx + cw - 18.0, bottom: ry + 30.0 };
            let h_dis = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: dis_rc, action: Action::DismissControlNotif(n.id) });
            ui.draw_btn(dis_rc, "Dismiss", false, h_dis);
        }
    }

    y + c2_h + 16.0
}

pub unsafe fn draw_tools_tab(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 178.0 };
    ui.draw_card(c1, "Quick Action Dock (Launch Direct From Notch)");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Show Quick Action Bar in Overview", "One-click Windows utilities right inside the top bar", st.settings.quick_actions_enabled, "quick_actions_enabled");

    let tools = [
        ("taskmgr", "Task Manager", 0usize),
        ("snip", "Screenshot Snip", 1usize),
        ("lock", "Lock PC", 2usize),
        ("display", "Display Settings", 3usize),
    ];
    let bw = (cw - 36.0 - 24.0) / 4.0;
    for (i, (id, lbl, idx)) in tools.iter().enumerate() {
        let on = st.settings.enabled_quick_tools.iter().any(|x| x == *id);
        let rc = D2D_RECT_F {
            left: cx + 18.0 + (i as f32) * (bw + 8.0),
            top: y + 96.0,
            right: cx + 18.0 + (i as f32) * (bw + 8.0) + bw,
            bottom: y + 128.0,
        };
        let hov = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::ToggleQuickTool(*idx) });
        ui.draw_btn(rc, lbl, on, hov);
    }

    let tm_rc = D2D_RECT_F { left: cx + 18.0, top: y + 138.0, right: cx + 210.0, bottom: y + 166.0 };
    let h_tm = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: tm_rc, action: Action::LaunchQuickTool(0) });
    ui.draw_btn(tm_rc, "Open Task Manager Now", true, h_tm);
    y += 194.0;

    // Live Tray Apps Card
    let mut tray_names: Vec<(String, String)> = st
        .runtime
        .tray_apps
        .iter()
        .map(|a| (a.name.clone(), a.status.clone()))
        .collect();
    if tray_names.is_empty() {
        for name in ["Discord", "WhatsApp", "NVIDIA", "OneDrive", "Security"] {
            tray_names.push((name.to_string(), "Preset".to_string()));
        }
    }
    let vis_tray = tray_names.len().min(6);
    let c2_h = 104.0 + (vis_tray.max(1) as f32) * 34.0;
    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + c2_h };
    ui.draw_card(c2, "Hidden System Tray Mirror");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Mirror Background Tray Apps in Notch", "Access background apps without hunting the bottom-right tray", st.settings.tray_dock_enabled, "tray_dock_enabled");

    for (i, (name, status)) in tray_names.iter().take(6).enumerate() {
        let ry = y + 92.0 + (i as f32) * 34.0;
        let pinned = st.settings.pinned_tray_apps.iter().any(|p| name.to_ascii_lowercase().contains(&p.to_ascii_lowercase()));
        ui.draw_text("Segoe UI Variable Text", &format!("{name}  ({status})"), D2D_RECT_F { left: cx + 22.0, top: ry, right: cx + cw - 120.0, bottom: ry + 28.0 }, 12.2, 1, 0, c(0xE2E8F0, 1.0));
        let p_rc = D2D_RECT_F { left: cx + cw - 110.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
        let h_p = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: p_rc, action: Action::TogglePinnedTrayApp(i) });
        ui.draw_btn(p_rc, if pinned { "In Notch" } else { "Hidden" }, pinned, h_p);
    }

    y + c2_h + 16.0
}

pub unsafe fn draw_dock_tab(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    let s = &st.settings.clone();
    let c1 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + 470.0 };
    ui.draw_card(c1, "Floating Liquid Glass Dock & Taskbar Integration");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 40.0, cw - 36.0, "Enable Liquid Glass Dock", "Show floating optical glass dock along your chosen screen edge", s.dock_enabled, "dock_enabled");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 84.0, cw - 36.0, "Replace Windows Taskbar", "Hide native taskbar when active; auto-restores cleanly on off or exit", s.dock_replace_taskbar, "dock_replace_taskbar");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 128.0, cw - 36.0, "Auto-Hide Dock", "Slide dock below the bezel until cursor approaches", s.dock_auto_hide, "dock_auto_hide");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 172.0, cw - 36.0, "Show Live Widgets in Dock", "Display Left/Right live widget pills flanking apps", s.dock_show_widgets, "dock_show_widgets");
    ui.draw_toggle(&mut st.hits, cx + 18.0, y + 216.0, cw - 36.0, "Only-Apps Mini Pill Mode", "Collapse widgets down to a compact floating apps capsule", s.dock_only_apps_pill, "dock_only_apps_pill");

    ui.draw_chip_group(&mut st.hits, cx + 18.0, y + 266.0, cw - 36.0, "Dock Screen Edge", &[
        ("Bottom Edge", s.dock_edge == lumora_core::DockEdge::Bottom, Action::SetDockEdge(lumora_core::DockEdge::Bottom)),
        ("Left Edge", s.dock_edge == lumora_core::DockEdge::Left, Action::SetDockEdge(lumora_core::DockEdge::Left)),
        ("Right Edge", s.dock_edge == lumora_core::DockEdge::Right, Action::SetDockEdge(lumora_core::DockEdge::Right)),
    ]);

    ui.draw_slider(&mut st.hits, cx + 18.0, y + 328.0, cw - 36.0, "Dock Icon Size", &format!("{:.0} px", s.dock_size), s.dock_size, 36.0, 68.0, "dock_size");
    ui.draw_slider(&mut st.hits, cx + 18.0, y + 378.0, cw - 36.0, "Hover Magnification", &format!("{:.2}x", s.dock_magnification), s.dock_magnification, 1.0, 1.75, "dock_magnification");

    let rst_tb_rc = D2D_RECT_F { left: cx + 18.0, top: y + 424.0, right: cx + 248.0, bottom: y + 456.0 };
    let h_tb = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: rst_tb_rc, action: Action::RestoreWindowsTaskbar });
    ui.draw_btn(rst_tb_rc, "Restore Windows Taskbar Now", false, h_tb);
    y += 486.0;

    let apps = st.settings.dock_pinned_apps.clone();
    let vis_apps = apps.len().min(10);
    let c2_h = 98.0 + (vis_apps.max(1) as f32) * 34.0;
    let c2 = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + c2_h };
    ui.draw_card(c2, &format!("Pinned Dock Apps ({})", apps.len()));

    let add_rc = D2D_RECT_F { left: cx + cw - 278.0, top: y + 12.0, right: cx + cw - 150.0, bottom: y + 38.0 };
    let h_add = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_rc, action: Action::AddDockApp });
    ui.draw_btn(add_rc, "Add App (.exe)...", true, h_add);

    let def_rc = D2D_RECT_F { left: cx + cw - 142.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_def = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: def_rc, action: Action::ResetDockApps });
    ui.draw_btn(def_rc, "Reset Defaults", false, h_def);

    if apps.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No apps pinned yet. Click Add App above or Reset Defaults.", D2D_RECT_F { left: cx + 18.0, top: y + 54.0, right: cx + cw - 18.0, bottom: y + 86.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, app) in apps.iter().take(10).enumerate() {
            let ry = y + 50.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 102.0, bottom: ry + 28.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 7.0, radiusY: 7.0 }, &rbg);
            }
            ui.draw_text("Segoe UI Variable Text", &format!("{}   ({})", app.name, app.target), D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 11.8, 1, 0, c(0xE2E8F0, 1.0));

            let rm_rc = D2D_RECT_F { left: cx + cw - 94.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_rm = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: rm_rc, action: Action::RemoveDockApp(i) });
            ui.draw_btn(rm_rc, "Remove", false, h_rm);
        }
    }

    y + c2_h + 16.0
}

pub unsafe fn draw_window_layouts_card(
    ui: &ControlUi,
    st: &mut ControlState,
    cx: f32,
    y: f32,
    cw: f32,
) -> f32 {
    let layouts = st.user_data.window_layouts.clone();
    let vis_l = layouts.len().min(5);
    let ly_h = 98.0 + (vis_l.max(1) as f32) * 34.0;
    let c_ly = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + ly_h };
    ui.draw_card(c_ly, &format!("Saved Window Layouts ({})", layouts.len()));
    let svl_rc = D2D_RECT_F { left: cx + cw - 196.0, top: y + 12.0, right: cx + cw - 18.0, bottom: y + 38.0 };
    let h_svl = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: svl_rc, action: Action::SaveWindowLayoutNow });
    ui.draw_btn(svl_rc, "Save Current Windows", true, h_svl);
    if layouts.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "Save window positions across monitors and restore them in 1 click.", D2D_RECT_F { left: cx + 18.0, top: y + 54.0, right: cx + cw - 18.0, bottom: y + 86.0 }, 12.0, 0, 0, c(0x94A3B8, 1.0));
    } else {
        for (i, ly) in layouts.iter().take(5).enumerate() {
            let ry = y + 50.0 + (i as f32) * 34.0;
            let row_rc = D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 178.0, bottom: ry + 28.0 };
            if let Ok(rbg) = ui.rt.CreateSolidColorBrush(&c(0xFFFFFF, 0.055), None) {
                ui.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: row_rc, radiusX: 8.0, radiusY: 8.0 }, &rbg);
            }
            ui.draw_text("Segoe UI Variable Text", &format!("{} ({} windows · {} monitor)", ly.name, ly.windows.len(), ly.monitor_count), D2D_RECT_F { left: row_rc.left + 10.0, right: row_rc.right - 8.0, ..row_rc }, 11.8, 1, 0, c(0xE2E8F0, 1.0));

            let rs_rc = D2D_RECT_F { left: cx + cw - 170.0, top: ry, right: cx + cw - 98.0, bottom: ry + 28.0 };
            let h_rs = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: rs_rc, action: Action::RestoreWindowLayout(i) });
            ui.draw_btn(rs_rc, "Restore", true, h_rs);

            let dl_rc = D2D_RECT_F { left: cx + cw - 92.0, top: ry, right: cx + cw - 18.0, bottom: ry + 28.0 };
            let h_dl = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: dl_rc, action: Action::DeleteWindowLayout(ly.id) });
            ui.draw_btn(dl_rc, "Delete", false, h_dl);
        }
    }
    y + ly_h + 16.0
}
