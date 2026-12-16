use crate::data::CalendarEventItem;

/// Parses RFC 5545 `.ics` calendar text into sorted upcoming events.
pub fn parse_ics_events(raw: &str, now_unix: u64, tz_offset_secs: i64) -> Vec<CalendarEventItem> {
    let unfolded = unfold_ics_lines(raw);
    let mut events = Vec::new();
    let mut in_event = false;
    let mut uid = String::new();
    let mut summary = String::new();
    let mut location = String::new();
    let mut start_unix = 0u64;
    let mut end_unix = 0u64;
    let mut all_day = false;

    for line in unfolded {
        if line == "BEGIN:VEVENT" {
            in_event = true;
            uid.clear();
            summary.clear();
            location.clear();
            start_unix = 0;
            end_unix = 0;
            all_day = false;
            continue;
        }
        if line == "END:VEVENT" {
            if in_event && !summary.trim().is_empty() && start_unix > 0 {
                // Keep events starting within past 2 hours up to +30 days
                let window_start = now_unix.saturating_sub(7200);
                let window_end = now_unix.saturating_add(30 * 86400);
                if (end_unix >= window_start || start_unix >= window_start) && start_unix <= window_end {
                    let time_label = format_event_time(start_unix, all_day, tz_offset_secs);
                    events.push(CalendarEventItem {
                        uid: if uid.is_empty() {
                            format!("{start_unix}-{}", summary.len())
                        } else {
                            uid.clone()
                        },
                        summary: unescape_ics_text(&summary),
                        location: unescape_ics_text(&location),
                        start_unix,
                        end_unix: end_unix.max(start_unix),
                        time_label,
                        all_day,
                    });
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some((prop, val)) = line.split_once(':') {
            let key = prop.split(';').next().unwrap_or(prop).to_ascii_uppercase();
            match key.as_str() {
                "UID" => uid = val.trim().to_string(),
                "SUMMARY" => summary = val.trim().to_string(),
                "LOCATION" => location = val.trim().to_string(),
                "DTSTART" => {
                    if let Some((ts, ad)) = parse_ics_datetime(val.trim(), tz_offset_secs) {
                        start_unix = ts;
                        all_day = ad;
                    }
                }
                "DTEND" => {
                    if let Some((ts, _)) = parse_ics_datetime(val.trim(), tz_offset_secs) {
                        end_unix = ts;
                    }
                }
                _ => {}
            }
        }
    }

    events.sort_by_key(|e| e.start_unix);
    events.truncate(24);
    events
}

fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in raw.lines() {
        let cleaned = line.trim_end_matches('\r');
        if cleaned.starts_with(' ') || cleaned.starts_with('\t') {
            if let Some(last) = out.last_mut() {
                last.push_str(&cleaned[1..]);
            }
        } else if !cleaned.is_empty() {
            out.push(cleaned.to_string());
        }
    }
    out
}

fn unescape_ics_text(s: &str) -> String {
    s.replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

/// Parses `YYYYMMDD` or `YYYYMMDDTHHMMSS[Z]` into unix seconds + `all_day` flag.
pub fn parse_ics_datetime(val: &str, tz_offset_secs: i64) -> Option<(u64, bool)> {
    let s = val.trim();
    if s.len() < 8 {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[4..6].parse().ok()?;
    let d: i64 = s[6..8].parse().ok()?;
    let days = days_from_civil(y, m, d);

    if s.len() >= 15 && &s[8..9] == "T" {
        let hh: i64 = s[9..11].parse().ok()?;
        let mm: i64 = s[11..13].parse().ok()?;
        let ss: i64 = s[13..15].parse().ok()?;
        let raw_secs = days * 86400 + hh * 3600 + mm * 60 + ss;
        let unix = if s.ends_with('Z') {
            raw_secs
        } else {
            raw_secs - tz_offset_secs
        };
        Some((unix.max(0) as u64, false))
    } else {
        let unix = (days * 86400 - tz_offset_secs).max(0) as u64;
        Some((unix, true))
    }
}

fn days_from_civil(mut y: i64, m: i64, d: i64) -> i64 {
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn format_event_time(start_unix: u64, all_day: bool, tz_offset_secs: i64) -> String {
    if all_day {
        return "All day".to_string();
    }
    let local = (start_unix as i64) + tz_offset_secs;
    let secs = local.rem_euclid(86400);
    let h24 = (secs / 3600) as u32;
    let min = ((secs % 3600) / 60) as u32;
    let ampm = if h24 >= 12 { "PM" } else { "AM" };
    let h12 = match h24 % 12 {
        0 => 12,
        v => v,
    };
    format!("{h12}:{min:02} {ampm}")
}
