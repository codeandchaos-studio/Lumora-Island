//! Offline astronomical prayer time and solar sun-arc calculator.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrayerTimesSnapshot {
    pub city: String,
    pub fajr: String,
    pub sunrise: String,
    pub dhuhr: String,
    pub asr: String,
    pub maghrib: String,
    pub isha: String,
    pub next_name: String,
    pub next_countdown: String,
    pub sun_progress: f32, // 0.0 (sunrise) .. 1.0 (sunset)
}

pub struct PrayerCityPreset {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub tz_hours: f64,
}

pub const PRAYER_CITIES: &[PrayerCityPreset] = &[
    PrayerCityPreset { name: "New York", lat: 40.7128, lon: -74.0060, tz_hours: -5.0 },
    PrayerCityPreset { name: "London", lat: 51.5074, lon: -0.1278, tz_hours: 0.0 },
    PrayerCityPreset { name: "Dubai", lat: 25.2048, lon: 55.2708, tz_hours: 4.0 },
    PrayerCityPreset { name: "Riyadh", lat: 24.7136, lon: 46.6753, tz_hours: 3.0 },
    PrayerCityPreset { name: "Istanbul", lat: 41.0082, lon: 28.9784, tz_hours: 3.0 },
    PrayerCityPreset { name: "Cairo", lat: 30.0444, lon: 31.2357, tz_hours: 2.0 },
    PrayerCityPreset { name: "Casablanca", lat: 33.5731, lon: -7.5898, tz_hours: 1.0 },
    PrayerCityPreset { name: "Kuala Lumpur", lat: 3.1390, lon: 101.6869, tz_hours: 8.0 },
    PrayerCityPreset { name: "Jakarta", lat: -6.2088, lon: 106.8456, tz_hours: 7.0 },
    PrayerCityPreset { name: "Mumbai", lat: 19.0760, lon: 72.8777, tz_hours: 5.5 },
];

fn fmt_hours(mut h: f64) -> String {
    while h < 0.0 {
        h += 24.0;
    }
    while h >= 24.0 {
        h -= 24.0;
    }
    let total_mins = (h * 60.0).round() as i32;
    let hh = (total_mins / 60) % 24;
    let mm = total_mins % 60;
    format!("{:02}:{:02}", hh, mm)
}

pub fn compute_prayer_times(
    city: &str,
    lat: f64,
    lon: f64,
    tz_hours: f64,
    now_unix: u64,
    local_tz_secs: i64,
) -> PrayerTimesSnapshot {
    let local_secs = now_unix as i64 + local_tz_secs;
    let day_secs = local_secs.rem_euclid(86_400) as f64;
    let now_hours = day_secs / 3600.0;

    // Day of year from unix timestamp
    let days = (local_secs / 86_400) as f64;
    let jd = days + 2440587.5;
    let d = jd - 2451545.0;

    let g = (357.529 + 0.98560028 * d).to_radians();
    let q = 280.459 + 0.98564736 * d;
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.00000036 * d).to_radians();

    let decl = (e.sin() * l.sin()).asin();
    let ra = (e.cos() * l.sin()).atan2(l.cos()).to_degrees() / 15.0;
    let eq_time = (q / 15.0 - ra).rem_euclid(24.0);
    let eq_t = if eq_time > 12.0 { eq_time - 24.0 } else { eq_time };
    let dhuhr = 12.0 + tz_hours - lon / 15.0 - eq_t;

    let hour_angle = |angle_deg: f64| -> f64 {
        let num = -angle_deg.to_radians().sin() - lat.to_radians().sin() * decl.sin();
        let den = lat.to_radians().cos() * decl.cos();
        let c = (num / den).clamp(-1.0, 1.0);
        c.acos().to_degrees() / 15.0
    };

    let sunrise_off = hour_angle(0.833);
    let fajr_off = hour_angle(18.0);
    let isha_off = hour_angle(17.0);
    let asr_angle = -(1.0 / (1.0 + (lat.to_radians() - decl).tan().abs())).atan().to_degrees();
    let asr_off = hour_angle(asr_angle);

    let fajr = dhuhr - fajr_off;
    let sunrise = dhuhr - sunrise_off;
    let asr = dhuhr + asr_off;
    let maghrib = dhuhr + sunrise_off;
    let isha = dhuhr + isha_off;

    let list = [
        ("Fajr", fajr),
        ("Sunrise", sunrise),
        ("Dhuhr", dhuhr),
        ("Asr", asr),
        ("Maghrib", maghrib),
        ("Isha", isha),
    ];

    let mut next_name = "Fajr".to_string();
    let mut diff_h = fajr + 24.0 - now_hours;
    for &(name, t) in &list {
        if t > now_hours {
            next_name = name.to_string();
            diff_h = t - now_hours;
            break;
        }
    }
    let dm = (diff_h * 60.0).round() as i32;
    let next_countdown = if dm >= 60 {
        format!("in {}h {:02}m", dm / 60, dm % 60)
    } else {
        format!("in {}m", dm.max(1))
    };

    let sun_progress = if maghrib > sunrise {
        ((now_hours - sunrise) / (maghrib - sunrise)).clamp(0.0, 1.0) as f32
    } else {
        0.5
    };

    PrayerTimesSnapshot {
        city: city.to_string(),
        fajr: fmt_hours(fajr),
        sunrise: fmt_hours(sunrise),
        dhuhr: fmt_hours(dhuhr),
        asr: fmt_hours(asr),
        maghrib: fmt_hours(maghrib),
        isha: fmt_hours(isha),
        next_name,
        next_countdown,
        sun_progress,
    }
}
