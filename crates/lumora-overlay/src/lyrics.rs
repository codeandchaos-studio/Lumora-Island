use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use lumora_core::updater::{fetch_https_text, url_encode_query};

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_sec: f64,
    pub text: String,
}

#[derive(Default)]
struct LyricsStore {
    cache: HashMap<String, Vec<LyricLine>>,
    in_flight: Vec<String>,
}

static LYRICS_STORE: LazyLock<Mutex<LyricsStore>> =
    LazyLock::new(|| Mutex::new(LyricsStore::default()));

pub fn track_key(artist: &str, title: &str) -> String {
    format!(
        "{}|{}",
        artist.trim().to_ascii_lowercase(),
        title.trim().to_ascii_lowercase()
    )
}

pub fn request_lyrics_if_needed(artist: &str, title: &str, duration_sec: f64) {
    let clean_title = clean_track_fragment(title);
    let clean_artist = clean_track_fragment(artist);
    if clean_title.is_empty() {
        return;
    }
    let key = track_key(artist, title);
    {
        let mut store = LYRICS_STORE.lock().unwrap();
        if store.cache.contains_key(&key) || store.in_flight.contains(&key) {
            return;
        }
        if store.cache.len() > 24 {
            store.cache.clear();
        }
        store.in_flight.push(key.clone());
    }

    let artist_q = clean_artist;
    let title_q = clean_title;
    std::thread::spawn(move || {
        let mut url = format!(
            "https://lrclib.net/api/get?track_name={}",
            url_encode_query(&title_q)
        );
        if !artist_q.is_empty() {
            url.push_str("&artist_name=");
            url.push_str(&url_encode_query(&artist_q));
        }
        if duration_sec > 15.0 && duration_sec < 3600.0 {
            url.push_str(&format!("&duration={:.0}", duration_sec));
        }

        let lines = match fetch_https_text(&url) {
            Ok(body) => parse_lrclib_json(&body),
            Err(_) => Vec::new(),
        };

        let mut store = LYRICS_STORE.lock().unwrap();
        store.in_flight.retain(|k| k != &key);
        store.cache.insert(key, lines);
    });
}

pub fn current_lyric_lines(
    artist: &str,
    title: &str,
    pos_sec: f64,
) -> Option<(String, Option<String>)> {
    let key = track_key(artist, title);
    let store = LYRICS_STORE.lock().unwrap();
    let lines = store.cache.get(&key)?;
    if lines.is_empty() {
        return None;
    }

    // If plain unsynced lyrics were returned (`time_sec < 0.0`), rotate slowly by playback time
    if lines[0].time_sec < 0.0 {
        let idx = ((pos_sec / 4.5).floor().max(0.0) as usize) % lines.len();
        let cur = lines[idx].text.clone();
        let next = lines.get(idx + 1).map(|l| l.text.clone());
        return Some((cur, next));
    }

    let mut active_idx = 0usize;
    for (i, line) in lines.iter().enumerate() {
        if line.time_sec <= pos_sec + 0.35 {
            active_idx = i;
        } else {
            break;
        }
    }
    let cur = lines.get(active_idx)?.text.clone();
    let next = lines.get(active_idx + 1).map(|l| l.text.clone());
    Some((cur, next))
}

fn clean_track_fragment(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for marker in [" (Official", " [Official", " (Lyrics", " [Lyrics", " - Topic"] {
        if let Some(idx) = s.find(marker) {
            s.truncate(idx);
        }
    }
    s.trim().to_string()
}

fn parse_lrclib_json(raw: &str) -> Vec<LyricLine> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    if let Some(synced) = val.get("syncedLyrics").and_then(|v| v.as_str()) {
        let parsed = parse_lrc(synced);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(plain) = val.get("plainLyrics").and_then(|v| v.as_str()) {
        return plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| LyricLine {
                time_sec: -1.0,
                text: l.to_string(),
            })
            .collect();
    }
    Vec::new()
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find(']') else {
            continue;
        };
        let stamp = &trimmed[1..close];
        let text = trimmed[close + 1..].trim();
        if text.is_empty() {
            continue;
        }
        if let Some((mm_str, ss_str)) = stamp.split_once(':') {
            if let (Ok(mm), Ok(ss)) = (mm_str.parse::<f64>(), ss_str.parse::<f64>()) {
                out.push(LyricLine {
                    time_sec: mm * 60.0 + ss,
                    text: text.to_string(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    out
}
