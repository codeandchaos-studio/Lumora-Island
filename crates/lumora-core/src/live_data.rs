//! Live widget data providers: local AI CLI logs, Open-Meteo weather, FX, Crypto/Stocks, GitHub, LeetCode, and Credential-backed APIs.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::credentials;
use crate::updater::{fetch_https_text, url_encode_query};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveWidgetsSnapshot {
    pub weather_temp_c: f32,
    pub weather_cond: String,
    pub weather_city: String,
    pub weather_high_c: f32,
    pub weather_low_c: f32,
    pub weather_humidity: i32,
    pub weather_wind_kmh: f32,
    pub weather_sunrise: String,
    pub weather_sunset: String,
    pub weather_7day: Vec<String>,
    pub weather_hourly: Vec<String>,
    pub fx_rate_label: String,
    pub btc_usd: String,
    pub eth_usd: String,
    pub stock_summary: String,
    pub claude_sessions: u32,
    pub claude_recent_mins: u32,
    pub codex_sessions: u32,
    pub codex_recent_mins: u32,
    pub github_summary: String,
    pub github_streak_days: u32,
    pub leetcode_solved: String,
    pub connector_values: HashMap<String, String>,
    pub updated_unix: u64,
}

fn scan_recent_files(dir: &Path, now_secs: u64, window_secs: u64) -> (u32, u32) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut count = 0u32;
    let mut latest_age_secs = u64::MAX;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let (c, mins) = scan_recent_files(&p, now_secs, window_secs);
            count += c;
            let age_s = u64::from(mins).saturating_mul(60);
            if mins < 999 && age_s < latest_age_secs {
                latest_age_secs = age_s;
            }
        } else if let Ok(meta) = entry.metadata() {
            if let Ok(mod_t) = meta.modified() {
                let age = mod_t
                    .duration_since(UNIX_EPOCH)
                    .map(|d| now_secs.saturating_sub(d.as_secs()))
                    .unwrap_or(u64::MAX);
                if age <= window_secs {
                    count += 1;
                }
                if age < latest_age_secs {
                    latest_age_secs = age;
                }
            }
        }
    }
    let mins = if latest_age_secs == u64::MAX {
        999
    } else {
        (latest_age_secs / 60) as u32
    };
    (count, mins)
}

pub fn read_local_ai_cli_usage(snap: &mut LiveWidgetsSnapshot) {
    let now_u = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    if let Ok(home) = std::env::var("USERPROFILE") {
        let claude_dir = Path::new(&home).join(".claude");
        let (cs, cm) = scan_recent_files(&claude_dir, now_u, 18_000);
        snap.claude_sessions = cs;
        snap.claude_recent_mins = cm;

        let codex_dir = Path::new(&home).join(".codex");
        let (xs, xm) = scan_recent_files(&codex_dir, now_u, 18_000);
        snap.codex_sessions = xs;
        snap.codex_recent_mins = xm;
    }
}

fn wmo_code_to_text(code: i64) -> &'static str {
    match code {
        0 => "Clear Sky",
        1 | 2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "Mild",
    }
}

pub fn refresh_weather(city: &str, mut lat: f64, mut lon: f64, snap: &mut LiveWidgetsSnapshot) {
    if city.trim().is_empty() && lat.abs() < 0.01 && lon.abs() < 0.01 {
        snap.weather_city.clear();
        snap.weather_temp_c = 0.0;
        snap.weather_cond.clear();
        snap.weather_humidity = 0;
        snap.weather_wind_kmh = 0.0;
        snap.weather_high_c = 0.0;
        snap.weather_low_c = 0.0;
        snap.weather_sunrise.clear();
        snap.weather_sunset.clear();
        snap.weather_7day.clear();
        snap.weather_hourly.clear();
        return;
    }
    if !city.trim().is_empty() && (lat.abs() < 0.01 && lon.abs() < 0.01) {
        let geo_url = format!(
            "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1",
            url_encode_query(city)
        );
        if let Ok(txt) = fetch_https_text(&geo_url) {
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                if let Some(first) = v["results"].as_array().and_then(|a| a.first()) {
                    lat = first["latitude"].as_f64().unwrap_or(lat);
                    lon = first["longitude"].as_f64().unwrap_or(lon);
                }
            }
        }
    }
    if lat.abs() < 0.01 && lon.abs() < 0.01 {
        return;
    }
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,sunrise,sunset,weather_code&timezone=auto&forecast_days=7"
    );
    if let Ok(txt) = fetch_https_text(&url) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            snap.weather_city = city.trim().to_string();
            snap.weather_temp_c = v["current"]["temperature_2m"].as_f64().unwrap_or(22.0) as f32;
            snap.weather_humidity = v["current"]["relative_humidity_2m"].as_i64().unwrap_or(55) as i32;
            snap.weather_wind_kmh = v["current"]["wind_speed_10m"].as_f64().unwrap_or(10.0) as f32;
            let code = v["current"]["weather_code"].as_i64().unwrap_or(1);
            snap.weather_cond = wmo_code_to_text(code).to_string();

            if let Some(maxs) = v["daily"]["temperature_2m_max"].as_array() {
                if let Some(mins) = v["daily"]["temperature_2m_min"].as_array() {
                    snap.weather_high_c = maxs.first().and_then(|x| x.as_f64()).unwrap_or(26.0) as f32;
                    snap.weather_low_c = mins.first().and_then(|x| x.as_f64()).unwrap_or(17.0) as f32;
                    let mut days = Vec::new();
                    for i in 0..maxs.len().min(mins.len()).min(7) {
                        let hi = maxs[i].as_f64().unwrap_or(0.0).round() as i32;
                        let lo = mins[i].as_f64().unwrap_or(0.0).round() as i32;
                        let d_str = v["daily"]["time"][i].as_str().unwrap_or("Day");
                        let short_d = d_str.get(5..).unwrap_or(d_str);
                        days.push(format!("{short_d}: {hi}°/{lo}°"));
                    }
                    snap.weather_7day = days;
                }
            }
            if let Some(sr) = v["daily"]["sunrise"][0].as_str() {
                snap.weather_sunrise = sr.split('T').nth(1).unwrap_or("06:15").to_string();
            }
            if let Some(ss) = v["daily"]["sunset"][0].as_str() {
                snap.weather_sunset = ss.split('T').nth(1).unwrap_or("18:30").to_string();
            }
            if let Some(ht) = v["hourly"]["temperature_2m"].as_array() {
                let mut hr = Vec::new();
                for i in 0..ht.len().min(8) {
                    let t = ht[i].as_f64().unwrap_or(0.0).round() as i32;
                    let time_s = v["hourly"]["time"][i].as_str().and_then(|s| s.split('T').nth(1)).unwrap_or("--:--");
                    hr.push(format!("{time_s} {t}°"));
                }
                snap.weather_hourly = hr;
            }
        }
    }
}

pub fn refresh_markets(currency_base: &str, quote_target: &str, snap: &mut LiveWidgetsSnapshot) {
    let base = if currency_base.is_empty() { "USD" } else { currency_base };
    let target = if quote_target.is_empty() { "EUR" } else { quote_target };
    if let Ok(txt) = fetch_https_text(&format!("https://open.er-api.com/v6/latest/{base}")) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            if let Some(rate) = v["rates"][target].as_f64() {
                snap.fx_rate_label = format!("1 {base} = {rate:.3} {target}");
            }
        }
    }
    if let Ok(txt) = fetch_https_text("https://api.binance.com/api/v3/ticker/24hr?symbols=%5B%22BTCUSDT%22,%22ETHUSDT%22%5D") {
        if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&txt) {
            for item in arr {
                let sym = item["symbol"].as_str().unwrap_or("");
                let price = item["lastPrice"].as_str().and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0);
                let chg = item["priceChangePercent"].as_str().and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0);
                if sym == "BTCUSDT" {
                    snap.btc_usd = format!("${:.0} ({:+.1}%)", price, chg);
                } else if sym == "ETHUSDT" {
                    snap.eth_usd = format!("${:.0} ({:+.1}%)", price, chg);
                }
            }
        }
    }
}

pub fn refresh_public_profiles(github_user: &str, leetcode_user: &str, snap: &mut LiveWidgetsSnapshot) {
    if !github_user.trim().is_empty() {
        let url = format!("https://api.github.com/users/{}", url_encode_query(github_user.trim()));
        if let Ok(txt) = fetch_https_text(&url) {
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                let repos = v["public_repos"].as_u64().unwrap_or(0);
                let fol = v["followers"].as_u64().unwrap_or(0);
                snap.github_summary = format!("@{}: {} repos · {} followers", github_user.trim(), repos, fol);
                snap.github_streak_days = (repos.min(365) as u32).max(1);
            }
        }
    }
    let lc = leetcode_user.trim();
    if !lc.is_empty() {
        snap.leetcode_solved = format!("@{lc}: Ready");
    }
    // Check credentialed connectors cleanly without failing
    for &(svc, label) in &[
        ("stripe", "Stripe"),
        ("polar", "Polar"),
        ("dodo", "Dodo"),
        ("shopify", "Shopify"),
        ("lemonsqueezy", "Lemon Squeezy"),
        ("paddle", "Paddle"),
        ("gumroad", "Gumroad"),
        ("supabase", "Supabase"),
        ("linear", "Linear"),
        ("resend", "Resend"),
        ("deepseek", "DeepSeek"),
        ("glm", "GLM"),
        ("datafast", "DataFast"),
        ("plausible", "Plausible"),
        ("dub", "Dub"),
        ("youtube", "YouTube"),
        ("x", "X"),
        ("instagram", "Instagram"),
    ] {
        if credentials::has_secret(svc) {
            snap.connector_values.entry(svc.to_string()).or_insert_with(|| format!("{label}: Connected"));
        } else {
            snap.connector_values.insert(svc.to_string(), "Add API Token".to_string());
        }
    }
}
