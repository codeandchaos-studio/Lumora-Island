use crate::data::ReminderItem;

/// Parses simple natural-language reminders such as:
/// - "call mom at 6 pm"
/// - "submit report tomorrow at 9:30am"
/// - "take break in 25m"
/// - "standup in 2 hours"
/// - "pay rent at 14:00"
pub fn parse_natural_reminder(raw: &str, now_unix: u64, tz_offset_secs: i64) -> ReminderItem {
    let trimmed = raw.trim();
    let lower = trimmed.to_lowercase();

    let mut due_unix = now_unix + 3600;
    let mut clean_text = trimmed.to_string();

    // 1. Relative: "in <N> m/min/minutes/h/hr/hours"
    if let Some((offset_secs, stripped)) = parse_relative_duration(&lower, trimmed) {
        due_unix = now_unix.saturating_add(offset_secs);
        clean_text = stripped;
    } else if let Some((secs_from_midnight, day_add, stripped)) =
        parse_clock_time(&lower, trimmed)
    {
        let local_now = (now_unix as i64) + tz_offset_secs;
        let local_day = local_now.div_euclid(86400);
        let mut target_local = (local_day + day_add) * 86400 + secs_from_midnight;
        if day_add == 0 && target_local <= local_now {
            target_local += 86400;
        }
        due_unix = (target_local - tz_offset_secs).max(now_unix as i64) as u64;
        clean_text = stripped;
    }

    if clean_text.is_empty() {
        clean_text = trimmed.to_string();
    }

    let due_label = format_due_label(due_unix, now_unix, tz_offset_secs);
    ReminderItem {
        id: now_unix.wrapping_mul(131) ^ (trimmed.len() as u64),
        text: clean_text,
        raw_input: trimmed.to_string(),
        due_unix,
        due_label,
        completed: false,
        triggered: false,
    }
}

fn parse_relative_duration(lower: &str, orig: &str) -> Option<(u64, String)> {
    let idx = lower.rfind(" in ")?;
    let tail = lower[idx + 4..].trim();
    let mut parts = tail.split_whitespace();
    let num_str = parts.next()?;
    let unit_str = parts.next().unwrap_or("");
    let (n, rest_unit) = split_leading_digits(num_str)?;
    let unit = if rest_unit.is_empty() { unit_str } else { rest_unit };
    let mult = if unit.starts_with('h') {
        3600u64
    } else if unit.starts_with('m') {
        60u64
    } else if unit.starts_with('s') {
        1u64
    } else if unit.starts_with('d') {
        86400u64
    } else {
        return None;
    };
    Some((n.saturating_mul(mult), orig[..idx].trim().to_string()))
}

fn parse_clock_time(lower: &str, orig: &str) -> Option<(i64, i64, String)> {
    let mut day_add = if lower.contains("tomorrow") || lower.contains("tmrw") {
        1i64
    } else {
        0i64
    };

    // Match "... at 6 pm", "... at 6:30pm", "... at 14:00", or trailing "6pm"
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for i in (0..tokens.len()).rev() {
        let tok = tokens[i].trim_end_matches(&[',', '.'][..]);
        let next = tokens.get(i + 1).map(|s| s.trim_end_matches(&[',', '.'][..]));
        if let Some((hour, min)) = try_parse_hm(tok, next) {
            // Strip time phrase from original string cleanly
            let needle = orig
                .to_lowercase()
                .rfind(tok)
                .unwrap_or(orig.len());
            let mut cut = needle;
            let prefix_lower = orig[..cut].trim_end().to_lowercase();
            if prefix_lower.ends_with(" at") {
                cut = prefix_lower.len() - 3;
            }
            if day_add > 0 {
                if let Some(pos) = orig[..cut].to_lowercase().rfind("tomorrow") {
                    cut = pos;
                }
            }
            let stripped = orig[..cut].trim().trim_end_matches(&['-', ':'][..]).trim();
            if hour < 24 && min < 60 {
                if day_add == 0 && lower.contains("next day") {
                    day_add = 1;
                }
                return Some(((hour * 3600 + min * 60) as i64, day_add, stripped.to_string()));
            }
        }
    }
    None
}

fn try_parse_hm(tok: &str, next: Option<&str>) -> Option<(u32, u32)> {
    let mut t = tok.to_string();
    let mut is_pm = false;
    let mut is_am = false;
    if t.ends_with("pm") {
        is_pm = true;
        t = t.trim_end_matches("pm").to_string();
    } else if t.ends_with("am") {
        is_am = true;
        t = t.trim_end_matches("am").to_string();
    } else if let Some(nx) = next {
        if nx == "pm" || nx == "p.m." {
            is_pm = true;
        } else if nx == "am" || nx == "a.m." {
            is_am = true;
        }
    }

    if !is_am && !is_pm && !t.contains(':') {
        return None;
    }
    let (mut h, m) = if let Some((hs, ms)) = t.split_once(':') {
        (hs.parse::<u32>().ok()?, ms.parse::<u32>().ok()?)
    } else {
        (t.parse::<u32>().ok()?, 0u32)
    };
    if is_pm && h < 12 {
        h += 12;
    } else if is_am && h == 12 {
        h = 0;
    }
    if h >= 24 || m >= 60 {
        return None;
    }
    Some((h, m))
}

fn split_leading_digits(s: &str) -> Option<(u64, &str)> {
    let idx = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if idx == 0 {
        return None;
    }
    let num = s[..idx].parse::<u64>().ok()?;
    Some((num, &s[idx..]))
}

pub fn format_due_label(due_unix: u64, now_unix: u64, tz_offset_secs: i64) -> String {
    let diff = due_unix.saturating_sub(now_unix);
    if diff < 60 {
        return "Now".to_string();
    }
    if diff < 3600 {
        return format!("In {}m", (diff + 30) / 60);
    }
    let local_due = (due_unix as i64) + tz_offset_secs;
    let local_now = (now_unix as i64) + tz_offset_secs;
    let due_day = local_due.div_euclid(86400);
    let now_day = local_now.div_euclid(86400);
    let secs = local_due.rem_euclid(86400);
    let h24 = (secs / 3600) as u32;
    let min = ((secs % 3600) / 60) as u32;
    let ampm = if h24 >= 12 { "PM" } else { "AM" };
    let h12 = match h24 % 12 {
        0 => 12,
        v => v,
    };
    let day_word = match due_day - now_day {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        d if d > 1 => format!("+{d}d"),
        _ => "Past".to_string(),
    };
    format!("{day_word} {h12}:{min:02} {ampm}")
}

pub fn local_tz_offset_secs() -> i64 {
    #[cfg(windows)]
    {
        use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        let mut tzi = TIME_ZONE_INFORMATION::default();
        unsafe {
            let state = GetTimeZoneInformation(&mut tzi);
            let bias_mins = match state {
                2 => tzi.Bias + tzi.DaylightBias,
                1 => tzi.Bias + tzi.StandardBias,
                _ => tzi.Bias,
            };
            return -(bias_mins as i64) * 60;
        }
    }
    #[cfg(not(windows))]
    {
        0
    }
}
