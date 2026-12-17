//! Secure pure-Rust localhost HTTP API on 127.0.0.1:18429 (for YouTube extension & React UI).
//!
//! Security controls:
//! - Loopback-only bind (127.0.0.1:18429).
//! - Strict Host header validation (DNS rebinding protection).
//! - Origin restriction (allows only extension origins, Tauri localhost, or no Origin).
//! - Payload size cap (4KB), message sanitization, HEX color validation, and rate limiting.

use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::AppRuntime;

const MAX_REQUEST_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 4096;

fn is_allowed_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    matches!(
        h.as_str(),
        "127.0.0.1:18429" | "localhost:18429" | "127.0.0.1" | "localhost"
    )
}

fn is_allowed_origin(origin: Option<&str>) -> bool {
    let Some(o) = origin else {
        return true;
    };
    let lower = o.trim().to_ascii_lowercase();
    lower.starts_with("chrome-extension://")
        || lower.starts_with("moz-extension://")
        || matches!(
            lower.as_str(),
            "tauri://localhost"
                | "http://tauri.localhost"
                | "https://tauri.localhost"
                | "http://localhost:1420"
                | "http://127.0.0.1:1420"
        )
}

fn sanitize_message(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(120)
        .collect()
}

fn sanitize_color(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "#EC4899".to_string();
    };
    let t = s.trim();
    if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        t.to_string()
    } else {
        "#EC4899".to_string()
    }
}

async fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    origin: Option<&str>,
    body: Option<String>,
) {
    let cors = match origin {
        Some(o) if is_allowed_origin(Some(o)) => {
            format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\n")
        }
        _ => String::new(),
    };

    let bytes = body.unwrap_or_default();
    let header = if status == 204 {
        format!(
            "HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, X-API-Token\r\nConnection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{cors}Content-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
    };
    let _ = stream.write_all(header.as_bytes()).await;
    if !bytes.is_empty() {
        let _ = stream.write_all(bytes.as_bytes()).await;
    }
}

async fn write_binary_response(
    stream: &mut TcpStream,
    content_type: &str,
    origin: Option<&str>,
    bytes: &[u8],
) {
    let cors = match origin {
        Some(o) if is_allowed_origin(Some(o)) => {
            format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\n")
        }
        _ => String::new(),
    };
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nCache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\n{cors}Content-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let _ = stream.write_all(header.as_bytes()).await;
    let _ = stream.write_all(bytes).await;
}

async fn handle_client(mut stream: TcpStream, runtime: Arc<AppRuntime>) {
    let mut buf = vec![0u8; MAX_REQUEST_BYTES];
    let Ok(n) = stream.read(&mut buf).await else {
        return;
    };
    if n == 0 {
        return;
    }
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let Some((head, mut body_part)) = req_str.split_once("\r\n\r\n") else {
        write_response(&mut stream, 400, "Bad Request", None, Some(r#"{"error":"bad_request"}"#.into())).await;
        return;
    };

    let mut lines = head.lines();
    let Some(first_line) = lines.next() else {
        return;
    };
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    let mut host = "";
    let mut origin: Option<&str> = None;
    let mut content_len: usize = 0;

    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "host" => host = v.trim(),
                "origin" => origin = Some(v.trim()),
                "content-length" => content_len = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    if !is_allowed_host(host) {
        write_response(&mut stream, 403, "Forbidden", None, Some(r#"{"error":"forbidden_host"}"#.into())).await;
        return;
    }
    if !is_allowed_origin(origin) {
        write_response(&mut stream, 403, "Forbidden", None, Some(r#"{"error":"forbidden_origin"}"#.into())).await;
        return;
    }

    if method == "OPTIONS" {
        write_response(&mut stream, 204, "No Content", origin, None).await;
        return;
    }

    if method == "GET" && path == "/status" {
        let payload = runtime.get_status_json();
        write_response(&mut stream, 200, "OK", origin, Some(payload.to_string())).await;
        return;
    }

    if method == "GET" {
        if let Some(filename) = path.strip_prefix("/skins/") {
            let dir = runtime.current_settings_dir();
            if let Some(bytes) = crate::skins::read_skin_png(&dir, filename) {
                write_binary_response(&mut stream, "image/png", origin, &bytes).await;
                return;
            }
            write_response(&mut stream, 404, "Not Found", origin, Some(r#"{"error":"skin_not_found"}"#.into())).await;
            return;
        }
    }

    if method == "POST" && (path == "/event" || path == "/action") {
        if content_len > MAX_BODY_BYTES {
            write_response(&mut stream, 400, "Bad Request", origin, Some(r#"{"error":"body_too_large"}"#.into())).await;
            return;
        }
        let mut owned_body = body_part.as_bytes().to_vec();
        while owned_body.len() < content_len {
            let mut extra = vec![0u8; (content_len - owned_body.len()).min(2048)];
            match stream.read(&mut extra).await {
                Ok(0) | Err(_) => break,
                Ok(m) => owned_body.extend_from_slice(&extra[..m]),
            }
        }
        body_part = std::str::from_utf8(&owned_body).unwrap_or("");
        let Ok(val) = serde_json::from_str::<Value>(body_part) else {
            write_response(&mut stream, 400, "Bad Request", origin, Some(r#"{"error":"invalid_json"}"#.into())).await;
            return;
        };

        if path == "/event" {
            let rate_limited = {
                let now = Instant::now();
                let mut last = runtime.last_event_ts.lock().unwrap();
                if now.duration_since(*last).as_millis() < 400 {
                    true
                } else {
                    *last = now;
                    false
                }
            };
            if rate_limited {
                write_response(&mut stream, 429, "Too Many Requests", origin, Some(r#"{"error":"rate_limited"}"#.into())).await;
                return;
            }
            let msg = sanitize_message(val.get("message").and_then(|x| x.as_str()).unwrap_or(""));
            if msg.is_empty() {
                write_response(&mut stream, 400, "Bad Request", origin, Some(r#"{"error":"empty_message"}"#.into())).await;
                return;
            }
            let accent = sanitize_color(val.get("accent").and_then(|x| x.as_str()));
            runtime.set_dialogue(msg, Some(accent));
            write_response(&mut stream, 200, "OK", origin, Some(json!({"ok": true}).to_string())).await;
            return;
        }

        let resp = runtime.handle_action(&val);
        write_response(&mut stream, 200, "OK", origin, Some(resp.to_string())).await;
        return;
    }

    write_response(&mut stream, 404, "Not Found", origin, Some(r#"{"error":"not_found"}"#.into())).await;
}

pub async fn start_local_api(runtime: Arc<AppRuntime>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:18429").await else {
        return;
    };
    loop {
        if let Ok((stream, _)) = listener.accept().await {
            let rt = Arc::clone(&runtime);
            tokio::spawn(async move {
                handle_client(stream, rt).await;
            });
        }
    }
}
