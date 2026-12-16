use std::time::{Duration, Instant};

use lumora_core::RgbaColor;
use crate::lyrics;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use crate::state::{ArtBuffer, GLOBAL_STATE, MediaCommand, MediaSourceEntry};
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(media_loop);
}

fn friendly_source_name(aumid: &str) -> String {
    let lower = aumid.to_ascii_lowercase();
    if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("msedge") {
        "Edge".to_string()
    } else if lower.contains("chrome") {
        "Chrome".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("vlc") {
        "VLC".to_string()
    } else if lower.contains("zune") || lower.contains("mediaplayer") {
        "Media Player".to_string()
    } else {
        aumid
            .split('!')
            .next()
            .unwrap_or(aumid)
            .split('.')
            .last()
            .unwrap_or("Media")
            .to_string()
    }
}

fn media_loop() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        unsafe { RoUninitialize() };
        return;
    };
    let Ok(manager) = op.get() else {
        unsafe { RoUninitialize() };
        return;
    };

    let mut last_art_key = String::new();
    let mut cached_art: Option<(ArtBuffer, Option<RgbaColor>)> = None;
    let mut art_gen = 0u64;

    while !should_stop() {
        let sessions = manager.GetSessions().ok();
        let current = manager.GetCurrentSession().ok();

        let mut source_entries = Vec::new();
        let mut session_list: Vec<(String, GlobalSystemMediaTransportControlsSession)> = Vec::new();
        if let Some(ref list) = sessions {
            let count = list.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(s) = list.GetAt(i) {
                    let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
                    let playing = s
                        .GetPlaybackInfo()
                        .and_then(|p| p.PlaybackStatus())
                        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                        .unwrap_or(false);
                    source_entries.push(MediaSourceEntry {
                        aumid: aumid.clone(),
                        display_name: friendly_source_name(&aumid),
                        is_playing: playing,
                    });
                    session_list.push((aumid, s));
                }
            }
        }

        let preferred = GLOBAL_STATE.lock().unwrap().preferred_source_aumid.clone();
        let active_session = preferred
            .as_ref()
            .and_then(|pref| {
                session_list
                    .iter()
                    .find(|(a, _)| a == pref)
                    .map(|(_, s)| s.clone())
            })
            .or(current);

        // Process queued media commands
        let cmds: Vec<MediaCommand> = {
            let mut st = GLOBAL_STATE.lock().unwrap();
            std::mem::take(&mut st.media_command_queue)
        };
        if let Some(ref s) = active_session {
            for cmd in cmds {
                match cmd {
                    MediaCommand::TogglePlayPause => {
                        let _ = s.TryTogglePlayPauseAsync().and_then(|a| a.get());
                    }
                    MediaCommand::Next => {
                        let _ = s.TrySkipNextAsync().and_then(|a| a.get());
                    }
                    MediaCommand::Previous => {
                        let _ = s.TrySkipPreviousAsync().and_then(|a| a.get());
                    }
                    MediaCommand::SeekRatio(ratio) => {
                        if let Ok(tl) = s.GetTimelineProperties() {
                            if let Ok(end) = tl.EndTime() {
                                let target_ticks = ((end.Duration as f64) * ratio.clamp(0.0, 1.0)) as i64;
                                let _ = s.TryChangePlaybackPositionAsync(target_ticks).and_then(|a| a.get());
                            }
                        }
                    }
                    MediaCommand::SelectSource(_) => {}
                }
            }
        }

        if let Some(ref s) = active_session {
            let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            let is_playing = s
                .GetPlaybackInfo()
                .and_then(|p| p.PlaybackStatus())
                .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                .unwrap_or(false);

            let (mut title, mut artist, mut album, mut thumb_ref) =
                (String::new(), String::new(), String::new(), None);
            if let Ok(props_op) = s.TryGetMediaPropertiesAsync() {
                if let Ok(props) = props_op.get() {
                    title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                    artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                    album = props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default();
                    thumb_ref = props.Thumbnail().ok();
                }
            }

            let mut pos_sec = 0.0;
            let mut dur_sec = 0.0;
            if let Ok(tl) = s.GetTimelineProperties() {
                let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
                let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
                let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
                dur_sec = ((end - start).max(0) as f64) / 10_000_000.0;
                pos_sec = ((pos - start).max(0) as f64) / 10_000_000.0;
            }

            let art_key = format!("{}|{}|{}", aumid, title, album);
            if art_key != last_art_key {
                last_art_key = art_key;
                cached_art = thumb_ref.as_ref().and_then(decode_thumbnail);
                art_gen = art_gen.wrapping_add(1);
            }

            let lyric_pair = if !title.is_empty() {
                lyrics::request_lyrics_if_needed(&artist, &title, dur_sec);
                lyrics::current_lyric_lines(&artist, &title, pos_sec)
            } else {
                None
            };
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.media_sources = source_entries;
            st.media.active = !title.is_empty() || is_playing;
            st.media.is_playing = is_playing;
            if is_playing {
                st.media.last_playing_at = Some(Instant::now());
            }
            if let Some((cur, nxt)) = lyric_pair {
                st.active_lyric = cur;
                st.next_lyric = nxt.unwrap_or_default();
            } else {
                st.active_lyric.clear();
                st.next_lyric.clear();
            }
            st.media.title = title;
            st.media.artist = artist;
            st.media.album = album;
            st.media.source_name = friendly_source_name(&aumid);
            st.media.source_aumid = aumid;
            st.media.position_sec = pos_sec;
            st.media.duration_sec = dur_sec;
            st.media.art_generation = art_gen;
            if let Some((ref buf, acc)) = cached_art {
                st.media.art_rgba = Some(buf.clone());
                st.media.accent = acc;
            } else {
                st.media.art_rgba = None;
                st.media.accent = None;
            }
            st.media.last_updated = Instant::now();
        } else {
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.media_sources = source_entries;
            st.media.active = false;
            st.media.is_playing = false;
            st.media.last_playing_at = None;
            st.active_lyric.clear();
            st.next_lyric.clear();
        }

        std::thread::sleep(Duration::from_millis(320));
    }

    unsafe { RoUninitialize() };
}

fn decode_thumbnail(thumb: &IRandomAccessStreamReference) -> Option<(ArtBuffer, Option<RgbaColor>)> {
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
    let pw = decoder.PixelWidth().ok()?;
    let ph = decoder.PixelHeight().ok()?;
    if pw == 0 || ph == 0 {
        return None;
    }
    let pixel_provider = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &windows::Graphics::Imaging::BitmapTransform::new().ok()?,
            windows::Graphics::Imaging::ExifOrientationMode::RespectExifOrientation,
            windows::Graphics::Imaging::ColorManagementMode::DoNotColorManage,
        )
        .ok()?
        .get()
        .ok()?;

    let buf = pixel_provider.DetachPixelData().ok()?;
    if buf.len() < 4 {
        return None;
    }

    // Sample bright accent color from album art
    let mut r_sum = 0.0f32;
    let mut g_sum = 0.0f32;
    let mut b_sum = 0.0f32;
    let mut weight_sum = 0.0f32;
    for px in buf.chunks_exact(4).step_by(17) {
        let b = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let r = px[2] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = max_c - min_c;
        if max_c > 0.2 && sat > 0.12 {
            let w = sat * max_c;
            r_sum += r * w;
            g_sum += g * w;
            b_sum += b * w;
            weight_sum += w;
        }
    }
    let accent = if weight_sum > 0.1 {
        Some(RgbaColor::new(
            (r_sum / weight_sum).clamp(0.2, 1.0),
            (g_sum / weight_sum).clamp(0.2, 1.0),
            (b_sum / weight_sum).clamp(0.2, 1.0),
            1.0,
        ))
    } else {
        None
    };

    Some((
        ArtBuffer {
            width: pw,
            height: ph,
            bgra: buf.to_vec(),
        },
        accent,
    ))
}
