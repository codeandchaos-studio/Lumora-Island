use lumora_core::{prayer, storage};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;

use crate::{Action, ControlState, ControlUi, EditingField, HitBox, c};

unsafe fn draw_input_box(
    ui: &ControlUi,
    rc: D2D_RECT_F,
    active: bool,
    value: &str,
    placeholder: &str,
) {
    if let (Ok(bg), Ok(bd)) = (
        ui.rt.CreateSolidColorBrush(&c(0x141720, 0.94), None),
        ui.rt.CreateSolidColorBrush(&c(if active { 0x0A84FF } else { 0xFFFFFF }, if active { 0.92 } else { 0.14 }), None),
    ) {
        let rr = D2D1_ROUNDED_RECT { rect: rc, radiusX: 9.0, radiusY: 9.0 };
        ui.rt.FillRoundedRectangle(&rr, &bg);
        ui.rt.DrawRoundedRectangle(&rr, &bd, if active { 1.4 } else { 0.9 }, None);
    }
    let text = if active {
        format!("{value}|")
    } else if value.is_empty() {
        placeholder.to_string()
    } else {
        value.to_string()
    };
    let col = if !active && value.is_empty() { c(0x7C8798, 1.0) } else { c(0xF5F5F7, 1.0) };
    ui.draw_text("Segoe UI Variable Text", &text, D2D_RECT_F { left: rc.left + 11.0, right: rc.right - 10.0, ..rc }, 12.0, 1, 0, col);
}

pub unsafe fn draw_focus_water_finance_world(
    ui: &mut ControlUi,
    st: &mut ControlState,
    cx: f32,
    mut y: f32,
    cw: f32,
) -> f32 {
    let s = &st.settings.clone();

    // 1. Focus Timer & Hydration Tracker Card
    let fw_h = 278.0;
    let c_fw = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + fw_h };
    ui.draw_card(c_fw, "Focus Pomodoro & Hydration Tracker (Synced with Notch)");

    ui.draw_chip_group(&mut st.hits, cx + 18.0, y + 40.0, cw * 0.56, "Work Length", &[
        ("15 min", s.pomodoro_work_mins == 15, Action::SetPomodoroWorkMins(15)),
        ("25 min", s.pomodoro_work_mins == 25, Action::SetPomodoroWorkMins(25)),
        ("45 min", s.pomodoro_work_mins == 45, Action::SetPomodoroWorkMins(45)),
        ("60 min", s.pomodoro_work_mins == 60, Action::SetPomodoroWorkMins(60)),
    ]);
    ui.draw_chip_group(&mut st.hits, cx + cw * 0.60, y + 40.0, cw * 0.40 - 18.0, "Break", &[
        ("5m", s.pomodoro_break_mins == 5, Action::SetPomodoroBreakMins(5)),
        ("10m", s.pomodoro_break_mins == 10, Action::SetPomodoroBreakMins(10)),
        ("15m", s.pomodoro_break_mins == 15, Action::SetPomodoroBreakMins(15)),
    ]);

    let cmd_btns: &[(&str, bool, u8)] = &[
        ("Start Focus", true, 0),
        ("Start Break", false, 1),
        ("Pause / Resume", false, 2),
        ("Stop Timer", false, 3),
    ];
    let cbw = (cw - 36.0 - 24.0) / 4.0;
    for (i, &(lbl, prim, cmd)) in cmd_btns.iter().enumerate() {
        let bx = cx + 18.0 + (i as f32) * (cbw + 8.0);
        let rc = D2D_RECT_F { left: bx, top: y + 106.0, right: bx + cbw, bottom: y + 138.0 };
        let h = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::ControlFocusCmd(cmd) });
        ui.draw_btn(rc, lbl, prim, h);
    }

    let water_ml = st.user_data.water_log.ml;
    let goal_ml = st.user_data.water_log.goal_ml.max(200);
    let pct = ((water_ml as f32 / goal_ml as f32) * 100.0).clamp(0.0, 100.0);
    ui.draw_text(
        "Segoe UI Variable Text",
        &format!("Today Hydration: {water_ml} / {goal_ml} ml ({pct:.0}%)"),
        D2D_RECT_F { left: cx + 18.0, top: y + 150.0, right: cx + 360.0, bottom: y + 174.0 },
        12.0,
        1,
        0,
        c(0xE2E8F0, 1.0),
    );
    let w_acts: &[(&str, bool, Action)] = &[
        ("+200 ml", true, Action::AddControlWaterMl(200)),
        ("+500 ml", false, Action::AddControlWaterMl(500)),
        ("Reset 0 ml", false, Action::ResetControlWater),
    ];
    for (i, &(lbl, prim, act)) in w_acts.iter().enumerate() {
        let wx = cx + cw - 332.0 + (i as f32) * 106.0;
        let rc = D2D_RECT_F { left: wx, top: y + 148.0, right: wx + 98.0, bottom: y + 178.0 };
        let h = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: act });
        ui.draw_btn(rc, lbl, prim, h);
    }
    ui.draw_chip_group(&mut st.hits, cx + 18.0, y + 194.0, cw - 36.0, "Daily Water Target", &[
        ("1,500 ml", s.water_goal_ml == 1500, Action::SetWaterGoal(1500)),
        ("2,000 ml", s.water_goal_ml == 2000, Action::SetWaterGoal(2000)),
        ("2,500 ml", s.water_goal_ml == 2500, Action::SetWaterGoal(2500)),
        ("3,000 ml", s.water_goal_ml == 3000, Action::SetWaterGoal(3000)),
    ]);
    y += fw_h + 16.0;

    // 2. Finance Tracker Card
    let entries = st.user_data.finance.entries.clone();
    let sym = st.user_data.finance.currency_symbol.clone();
    let budget = st.user_data.finance.monthly_budget;
    let inc: f64 = entries.iter().filter(|e| e.is_income).map(|e| e.amount).sum();
    let exp: f64 = entries.iter().filter(|e| !e.is_income).map(|e| e.amount).sum();
    let inc = if inc.abs() < 0.005 { 0.0 } else { inc };
    let exp = if exp.abs() < 0.005 { 0.0 } else { exp };
    let bal = {
        let b = inc - exp;
        if b.abs() < 0.005 { 0.0 } else { b }
    };
    let budget_disp = if budget.abs() < 0.005 { 0.0 } else { budget };

    let inc_u = inc.max(0.0).round() as u64;
    let exp_u = exp.max(0.0).round() as u64;
    let budget_u = budget_disp.max(0.0).round() as u64;

    let fin_rows = entries.len().min(4).max(1);
    let fin_h = 204.0 + (fin_rows as f32) * 34.0;
    let c_fin = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + fin_h };
    ui.draw_card(
        c_fin,
        &format!("Finance Tracker - Balance: {sym}{bal:.2}  (In {sym}{inc_u} | Out {sym}{exp_u} | Budget {sym}{budget_u})"),
    );

    ui.draw_chip_group(&mut st.hits, cx + 18.0, y + 40.0, 290.0, "Currency", &[
        ("$", sym == "$", Action::SetFinanceCurrency("$")),
        ("€", sym == "€", Action::SetFinanceCurrency("€")),
        ("£", sym == "£", Action::SetFinanceCurrency("£")),
        ("₹", sym == "₹", Action::SetFinanceCurrency("₹")),
        ("¥", sym == "¥", Action::SetFinanceCurrency("¥")),
    ]);

    let bd_rc = D2D_RECT_F { left: cx + 324.0, top: y + 60.0, right: cx + 490.0, bottom: y + 92.0 };
    st.hits.push(HitBox { rect: bd_rc, action: Action::FocusFinBudgetInput });
    draw_input_box(ui, bd_rc, st.editing == EditingField::FinBudget, &st.fin_budget_draft, "Monthly budget...");

    let set_bd_rc = D2D_RECT_F { left: cx + 498.0, top: y + 60.0, right: cx + 598.0, bottom: y + 92.0 };
    let h_sbd = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: set_bd_rc, action: Action::SaveFinanceBudget });
    ui.draw_btn(set_bd_rc, "Set Budget", false, h_sbd);

    let clr_fin_rc = D2D_RECT_F { left: cx + cw - 118.0, top: y + 60.0, right: cx + cw - 18.0, bottom: y + 92.0 };
    let h_cf = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: clr_fin_rc, action: Action::ClearControlFinance });
    ui.draw_btn(clr_fin_rc, "Clear All", false, h_cf);

    // Row 2: Add Expense / Income Transaction
    let mode_rc = D2D_RECT_F { left: cx + 18.0, top: y + 106.0, right: cx + 134.0, bottom: y + 140.0 };
    let h_md = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: mode_rc, action: Action::ToggleControlFinanceMode });
    ui.draw_btn(mode_rc, if st.fin_is_income { "Type: Income" } else { "Type: Expense" }, st.fin_is_income, h_md);

    let amt_rc = D2D_RECT_F { left: cx + 144.0, top: y + 106.0, right: cx + 276.0, bottom: y + 140.0 };
    st.hits.push(HitBox { rect: amt_rc, action: Action::FocusFinAmountInput });
    draw_input_box(ui, amt_rc, st.editing == EditingField::FinAmount, &st.fin_amount_draft, "Amount (e.g. 12.50)");

    let cat_rc = D2D_RECT_F { left: cx + 286.0, top: y + 106.0, right: cx + cw - 140.0, bottom: y + 140.0 };
    st.hits.push(HitBox { rect: cat_rc, action: Action::FocusFinCatInput });
    draw_input_box(ui, cat_rc, st.editing == EditingField::FinCategory, &st.fin_cat_draft, "Category / note (e.g. Salary or Coffee)");

    let add_fin_rc = D2D_RECT_F { left: cx + cw - 130.0, top: y + 106.0, right: cx + cw - 18.0, bottom: y + 140.0 };
    let h_af = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_fin_rc, action: Action::AddControlFinanceEntry });
    ui.draw_btn(add_fin_rc, "Add Entry", true, h_af);

    if entries.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No finance transactions yet. Enter amount and category above to start.", D2D_RECT_F { left: cx + 18.0, top: y + 154.0, right: cx + cw - 18.0, bottom: y + 182.0 }, 11.5, 0, 0, c(0x98989D, 1.0));
    } else {
        for (i, item) in entries.iter().rev().take(4).enumerate() {
            let ry = y + 152.0 + (i as f32) * 34.0;
            let sign = if item.is_income { "+" } else { "-" };
            let txt = format!("{sign}{sym}{:.2}  ·  {} ({})", item.amount, item.category, item.date_label);
            let col = if item.is_income { c(0x30D158, 1.0) } else { c(0xE2E8F0, 1.0) };
            ui.draw_text("Segoe UI Variable Text", &txt, D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 102.0, bottom: ry + 28.0 }, 12.0, 1, 0, col);
            let del_rc = D2D_RECT_F { left: cx + cw - 92.0, top: ry + 2.0, right: cx + cw - 18.0, bottom: ry + 26.0 };
            let h_dl = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: del_rc, action: Action::DeleteControlFinanceEntry(item.id) });
            ui.draw_btn(del_rc, "Delete", false, h_dl);
        }
    }
    y += fin_h + 16.0;

    // 3. Weather & Worship World Card
    let live = storage::load_live_widgets_snapshot();
    let w_status = if s.weather_city.trim().is_empty() {
        "No Weather city configured".to_string()
    } else if live.weather_city.trim().is_empty() {
        format!("City saved: {} (syncing...)", s.weather_city)
    } else {
        format!("Live: {}  {:.0}°  ({})", live.weather_city, live.weather_temp_c, live.weather_cond)
    };
    let wc_h = 226.0;
    let c_world = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + wc_h };
    ui.draw_card(c_world, "Weather City & Worship / Prayer Schedule");

    let city_rc = D2D_RECT_F { left: cx + 18.0, top: y + 40.0, right: cx + cw - 252.0, bottom: y + 74.0 };
    st.hits.push(HitBox { rect: city_rc, action: Action::FocusWeatherCityInput });
    draw_input_box(ui, city_rc, st.editing == EditingField::WeatherCity, &st.weather_draft, "Enter weather city (e.g. Mumbai, London, Tokyo)");

    let sv_wc_rc = D2D_RECT_F { left: cx + cw - 242.0, top: y + 40.0, right: cx + cw - 114.0, bottom: y + 74.0 };
    let h_swc = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: sv_wc_rc, action: Action::SaveFeedHandles });
    ui.draw_btn(sv_wc_rc, "Save & Fetch", true, h_swc);

    let clr_wc_rc = D2D_RECT_F { left: cx + cw - 106.0, top: y + 40.0, right: cx + cw - 18.0, bottom: y + 74.0 };
    let h_cwc = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: clr_wc_rc, action: Action::ClearWeatherCity });
    ui.draw_btn(clr_wc_rc, "Clear", false, h_cwc);

    ui.draw_text("Segoe UI Variable Text", &w_status, D2D_RECT_F { left: cx + 18.0, top: y + 78.0, right: cx + cw - 18.0, bottom: y + 98.0 }, 11.2, 0, 0, c(0x98989D, 1.0));

    ui.draw_text(
        "Segoe UI Variable Text",
        if s.prayer_city.is_empty() { "Worship / Prayer City: Not Selected" } else { "Worship / Prayer City:" },
        D2D_RECT_F { left: cx + 18.0, top: y + 104.0, right: cx + 320.0, bottom: y + 124.0 },
        11.8,
        1,
        0,
        c(0xE2E8F0, 1.0),
    );
    let clr_pr_rc = D2D_RECT_F { left: cx + cw - 122.0, top: y + 100.0, right: cx + cw - 18.0, bottom: y + 126.0 };
    let h_cpr = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: clr_pr_rc, action: Action::ClearPrayerCity });
    ui.draw_btn(clr_pr_rc, "Off / Clear", s.prayer_city.is_empty(), h_cpr);

    let cols = 5usize;
    let pg_w = (cw - 36.0 - 8.0 * (cols as f32 - 1.0)) / cols as f32;
    for (i, city) in prayer::PRAYER_CITIES.iter().enumerate() {
        let row = i / cols;
        let col = i % cols;
        let px0 = cx + 18.0 + (col as f32) * (pg_w + 8.0);
        let py0 = y + 134.0 + (row as f32) * 38.0;
        let rc = D2D_RECT_F { left: px0, top: py0, right: px0 + pg_w, bottom: py0 + 32.0 };
        let act = s.prayer_city.eq_ignore_ascii_case(city.name);
        let h_pc = st.hovered_idx == Some(st.hits.len());
        st.hits.push(HitBox { rect: rc, action: Action::SelectPrayerCity(i) });
        ui.draw_btn(rc, city.name, act, h_pc);
    }

    y + wc_h + 16.0
}

pub unsafe fn draw_pinned_sites_card(
    ui: &mut ControlUi,
    st: &mut ControlState,
    cx: f32,
    y: f32,
    cw: f32,
) -> f32 {
    let sites = st.user_data.pinned_sites.clone();
    let rows = sites.len().min(4).max(1);
    let h = 112.0 + (rows as f32) * 34.0;
    let c_sites = D2D_RECT_F { left: cx, top: y, right: cx + cw, bottom: y + h };
    ui.draw_card(c_sites, &format!("Pinned Web Sites for Notch Launchpad ({}/4)", sites.len()));

    let name_rc = D2D_RECT_F { left: cx + 18.0, top: y + 42.0, right: cx + 220.0, bottom: y + 76.0 };
    st.hits.push(HitBox { rect: name_rc, action: Action::FocusSiteNameInput });
    draw_input_box(ui, name_rc, st.editing == EditingField::SiteName, &st.site_name_draft, "Label (e.g. YouTube)");

    let url_rc = D2D_RECT_F { left: cx + 230.0, top: y + 42.0, right: cx + cw - 134.0, bottom: y + 76.0 };
    st.hits.push(HitBox { rect: url_rc, action: Action::FocusSiteUrlInput });
    draw_input_box(ui, url_rc, st.editing == EditingField::SiteUrl, &st.site_url_draft, "https://example.com");

    let add_rc = D2D_RECT_F { left: cx + cw - 124.0, top: y + 42.0, right: cx + cw - 18.0, bottom: y + 76.0 };
    let h_add = st.hovered_idx == Some(st.hits.len());
    st.hits.push(HitBox { rect: add_rc, action: Action::AddControlSite });
    ui.draw_btn(add_rc, "Pin Site", true, h_add);

    if sites.is_empty() {
        ui.draw_text("Segoe UI Variable Text", "No pinned sites yet. Add up to 4 websites above to launch directly from the Notch.", D2D_RECT_F { left: cx + 18.0, top: y + 88.0, right: cx + cw - 18.0, bottom: y + 116.0 }, 11.5, 0, 0, c(0x98989D, 1.0));
    } else {
        for (i, site) in sites.iter().take(4).enumerate() {
            let ry = y + 88.0 + (i as f32) * 34.0;
            ui.draw_text("Segoe UI Variable Text", &format!("{}  -  {}", site.name, site.url), D2D_RECT_F { left: cx + 18.0, top: ry, right: cx + cw - 180.0, bottom: ry + 28.0 }, 11.8, 1, 0, c(0xE2E8F0, 1.0));
            let op_rc = D2D_RECT_F { left: cx + cw - 170.0, top: ry + 2.0, right: cx + cw - 100.0, bottom: ry + 26.0 };
            let h_op = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: op_rc, action: Action::OpenControlSite(i) });
            ui.draw_btn(op_rc, "Open", false, h_op);
            let rm_rc = D2D_RECT_F { left: cx + cw - 92.0, top: ry + 2.0, right: cx + cw - 18.0, bottom: ry + 26.0 };
            let h_rm = st.hovered_idx == Some(st.hits.len());
            st.hits.push(HitBox { rect: rm_rc, action: Action::RemoveControlSite(i) });
            ui.draw_btn(rm_rc, "Remove", false, h_rm);
        }
    }

    y + h + 16.0
}
