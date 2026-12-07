use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lumora_core::{ShelfItem, storage};

use crate::state::GLOBAL_STATE;

static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);
static SERVER_STOP: AtomicBool = AtomicBool::new(false);

fn local_ipv4() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

fn generate_pin() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    format!("{:04}", 1000 + (nanos % 9000))
}

pub fn ensure_started(pin_enabled: bool) {
    if SERVER_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    SERVER_STOP.store(false, Ordering::SeqCst);

    let pin = if pin_enabled {
        generate_pin()
    } else {
        String::new()
    };

    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("0.0.0.0:0") else {
            SERVER_RUNNING.store(false, Ordering::SeqCst);
            return;
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let ip = local_ipv4();
        let url = format!("http://{ip}:{port}/");

        {
            let mut st = GLOBAL_STATE.lock().unwrap();
            st.lan_drop.running = true;
            st.lan_drop.url = url;
            st.lan_drop.pin = pin.clone();
            st.lan_drop.last_event = "Listening on Wi-Fi".to_string();
        }

        let _ = listener.set_nonblocking(true);
        while !SERVER_STOP.load(Ordering::Relaxed) && !crate::watchers::should_stop() {
            match listener.accept() {
                Ok((stream, _)) => {
                    let pin_copy = pin.clone();
                    std::thread::spawn(move || handle_client(stream, &pin_copy));
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(60));
                }
                Err(_) => break,
            }
        }

        let mut st = GLOBAL_STATE.lock().unwrap();
        st.lan_drop.running = false;
        SERVER_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn stop() {
    SERVER_STOP.store(true, Ordering::SeqCst);
}

fn handle_client(mut stream: TcpStream, expected_pin: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut chunk = [0u8; 8192];
    let mut header_end = None;
    let mut content_len = 0usize;

    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = find_bytes(&buf, b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let hdr_str = String::from_utf8_lossy(&buf[..pos]);
                        for line in hdr_str.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse::<usize>().unwrap_or(0);
                                }
                            }
                        }
                    }
                }
                if let Some(hend) = header_end {
                    if buf.len() >= hend + content_len || buf.len() > 25 * 1024 * 1024 {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }

    let Some(hend) = header_end else {
        return;
    };
    let hdr_str = String::from_utf8_lossy(&buf[..hend - 4]).to_string();
    let first_line = hdr_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let target = parts.next().unwrap_or("/");

    if method == "GET" && target.starts_with('/') {
        if let Some(idx_str) = target.strip_prefix("/file/") {
            if let Ok(idx) = idx_str.parse::<usize>() {
                let data = storage::load_user_data();
                if let Some(item) = data.shelf_items.get(idx) {
                    if let Ok(bytes) = fs::read(&item.path) {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            item.name.replace('"', ""),
                            bytes.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.write_all(&bytes);
                        return;
                    }
                }
            }
        }

        let data = storage::load_user_data();
        let mut links = String::new();
        for (i, item) in data.shelf_items.iter().take(12).enumerate() {
            links.push_str(&format!(
                "<li><a href=\"/file/{i}\">{}</a> <span>({} KB)</span></li>",
                escape_html(&item.name),
                (item.size_bytes / 1024).max(1)
            ));
        }
        if links.is_empty() {
            links = "<li style='color:#94A3B8'>No parked files yet</li>".to_string();
        }
        let pin_block = if expected_pin.is_empty() {
            String::new()
        } else {
            "<label style='display:block;margin-bottom:10px;'>4-Digit PIN: <input type='text' name='pin' maxlength='4' required style='padding:8px;border-radius:8px;border:1px solid #334155;background:#0F172A;color:#F8FAFC;width:90px;'/></label>".to_string()
        };

        let page = format!(
            "<!DOCTYPE html><html><head><meta name='viewport' content='width=device-width,initial-scale=1'><title>Lumora Drop</title>\
            <style>body{{margin:0;padding:20px;background:#05070B;color:#F1F5F9;font-family:system-ui,sans-serif;}} \
            .card{{max-width:440px;margin:0 auto;background:#0B101B;border:1px solid #1E293B;border-radius:16px;padding:20px;}} \
            button{{background:#1D63FF;color:#fff;border:0;border-radius:10px;padding:10px 16px;font-weight:600;width:100%;margin-top:10px;}} \
            a{{color:#22D3EE;text-decoration:none;}} li{{margin:8px 0;}}</style></head>\
            <body><div class='card'><h2>Lumora Drop</h2><p style='color:#94A3B8;font-size:13px;'>Send files directly to File Shelf over Wi-Fi.</p>\
            <form method='POST' action='/upload' enctype='multipart/form-data'>{pin_block}\
            <input type='file' name='file' required style='margin:8px 0;color:#CBD5E1;width:100%;'/>\
            <button type='submit'>Send to PC</button></form>\
            <h3 style='margin-top:22px;font-size:15px;'>Parked on PC</h3><ul>{links}</ul></div></body></html>"
        );
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            page.len(),
            page
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "POST" && target.starts_with("/upload") {
        let body = &buf[hend..];
        let boundary = hdr_str
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("content-type:"))
            .and_then(|l| l.split("boundary=").nth(1))
            .map(|b| format!("--{}", b.trim().trim_matches('"')))
            .unwrap_or_default();

        if boundary.is_empty() {
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\nBad multipart");
            return;
        }

        if !expected_pin.is_empty() {
            let body_lossy = String::from_utf8_lossy(body);
            if !body_lossy.contains(expected_pin) {
                let _ = stream.write_all(
                    b"HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid PIN",
                );
                return;
            }
        }

        if let Some((filename, file_bytes)) = extract_multipart_file(body, boundary.as_bytes()) {
            let shelf_dir = storage::shelf_dir();
            let _ = fs::create_dir_all(&shelf_dir);
            let safe_name: String = filename
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "._- ".contains(*c))
                .collect();
            let final_name = if safe_name.trim().is_empty() {
                "phone-upload.bin".to_string()
            } else {
                safe_name
            };
            let dest = shelf_dir.join(&final_name);
            if fs::write(&dest, &file_bytes).is_ok() {
                let now_unix = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let mut data = storage::load_user_data();
                data.shelf_items.insert(
                    0,
                    ShelfItem {
                        name: final_name.clone(),
                        path: dest.to_string_lossy().to_string(),
                        size_bytes: file_bytes.len() as u64,
                        stack: "Work".to_string(),
                        added_unix: now_unix,
                    },
                );
                let _ = storage::save_user_data(&data);

                let mut st = GLOBAL_STATE.lock().unwrap();
                st.lan_drop.last_event = format!("Received {final_name}");
                st.parked_shelf.label = format!("Received {final_name}");
                st.parked_shelf.stack = "Work".to_string();
                st.parked_shelf.until =
                    Some(std::time::Instant::now() + Duration::from_millis(2000));
            }
            let _ = stream.write_all(
                b"HTTP/1.1 303 See Other\r\nLocation: /\r\nConnection: close\r\n\r\n",
            );
            return;
        }
    }

    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\nNot Found");
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_multipart_file(body: &[u8], boundary: &[u8]) -> Option<(String, Vec<u8>)> {
    let mut pos = 0usize;
    while let Some(rel) = find_bytes(&body[pos..], boundary) {
        let part_start = pos + rel + boundary.len();
        if part_start + 2 >= body.len() {
            break;
        }
        let next_rel = find_bytes(&body[part_start..], boundary)?;
        let part = &body[part_start..part_start + next_rel];
        if let Some(hdr_end) = find_bytes(part, b"\r\n\r\n") {
            let hdr = String::from_utf8_lossy(&part[..hdr_end]);
            if let Some(fn_pos) = hdr.find("filename=\"") {
                let after = &hdr[fn_pos + 10..];
                if let Some(end_q) = after.find('"') {
                    let name = after[..end_q].to_string();
                    let content_start = hdr_end + 4;
                    let content_end = part.len().saturating_sub(2);
                    if content_end >= content_start {
                        return Some((name, part[content_start..content_end].to_vec()));
                    }
                }
            }
        }
        pos = part_start + next_rel;
    }
    None
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
