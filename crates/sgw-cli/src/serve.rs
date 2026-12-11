//! Minimal local HTTP server for the HTML dashboard.
//!
//! Deliberately dependency-free: a loopback-only listener plus a tiny request
//! parser is enough to serve the self-contained dashboard and a couple of JSON
//! endpoints. No external assets, no auth, no remote binding.

use anyhow::Context;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use crate::html::render_dashboard_html;
use sgw_core::Store;

/// Run the loopback dashboard server until interrupted.
pub fn serve(db: &str, port: u16, open_browser: bool, limit: u32) -> anyhow::Result<()> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).with_context(|| format!("binding {addr}"))?;
    let url = format!("http://{addr}");
    println!("sgw serve listening on {url}");
    println!("  dashboard: {url}/       db: {db}");
    println!("  data:      {url}/api/data");
    println!("  stop with ctrl-c");

    if open_browser {
        open_url(&url);
    }

    let db = Arc::new(db.to_string());
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let db = Arc::clone(&db);
                std::thread::spawn(move || {
                    if let Err(err) = handle_connection(stream, &db, limit) {
                        eprintln!("request failed: {err:#}");
                    }
                });
            }
            Err(err) => eprintln!("accept failed: {err}"),
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, db: &str, limit: u32) -> anyhow::Result<()> {
    let clone = stream.try_clone()?;
    let mut reader = BufReader::new(clone);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        if header == "\r\n" || header == "\n" {
            break;
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target, String::new()),
    };

    let response = match route(&method, &path, &query, db, limit) {
        Ok(response) => response,
        Err(err) => Response::json(
            500,
            format!(
                r#"{{"ok":false,"error":{}}}"#,
                serde_json::to_string(&format!("{err:#}"))?
            ),
        ),
    };
    write_response(
        &mut stream,
        response.status,
        response.content_type,
        &response.body,
    )
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

impl Response {
    fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type,
            body: body.into(),
        }
    }

    fn html(body: String) -> Self {
        Self::new(200, "text/html; charset=utf-8", body)
    }

    fn json(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self::new(status, "application/json", body)
    }
}

fn route(method: &str, path: &str, query: &str, db: &str, limit: u32) -> anyhow::Result<Response> {
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            let store = Store::open(db)?;
            let dashboard = store.dashboard(limit)?;
            Ok(Response::html(render_dashboard_html(&dashboard, true)))
        }
        ("GET", "/api/data") => {
            let store = Store::open(db)?;
            let dashboard = store.dashboard(limit)?;
            Ok(Response::json(200, serde_json::to_vec_pretty(&dashboard)?))
        }
        ("POST", "/api/watch") => watch_route(query, db),
        ("POST", "/api/ignore") => ignore_route(query, db),
        ("GET", "/health") => Ok(Response::new(200, "text/plain", "ok")),
        ("GET", "/favicon.ico") => Ok(Response::new(204, "text/plain", "")),
        _ => Ok(Response::new(404, "text/plain; charset=utf-8", "not found")),
    }
}

fn ignore_route(query: &str, db: &str) -> anyhow::Result<Response> {
    let params = parse_query(query);
    let Some(item_id) = params
        .iter()
        .find(|(key, _)| key == "item_id")
        .and_then(|(_, value)| value.parse::<i64>().ok())
    else {
        return Ok(Response::json(
            400,
            r#"{"ok":false,"error":"item_id required"}"#,
        ));
    };
    let action = params
        .iter()
        .find(|(key, _)| key == "action")
        .map(|(_, value)| value.as_str())
        .unwrap_or("add");
    let reason = params
        .iter()
        .find(|(key, _)| key == "reason")
        .map(|(_, value)| value.clone())
        .filter(|value| !value.trim().is_empty());

    let mut store = Store::open(db)?;
    match action {
        "add" => {
            if !store.item_exists(item_id)? {
                return Ok(Response::json(
                    404,
                    format!(
                        r#"{{"ok":false,"item_id":{item_id},"error":"item is not in the local store yet"}}"#
                    ),
                ));
            }
            store.upsert_ignored_item(item_id, reason.as_deref(), chrono::Utc::now())?;
            Ok(Response::json(
                200,
                format!(r#"{{"ok":true,"item_id":{item_id},"action":"ignore"}}"#),
            ))
        }
        "remove" => {
            let removed = store.remove_ignored_item(item_id)?;
            Ok(Response::json(
                200,
                format!(
                    r#"{{"ok":true,"item_id":{item_id},"action":"unignore","removed":{removed}}}"#
                ),
            ))
        }
        other => Ok(Response::json(
            400,
            format!(
                r#"{{"ok":false,"error":{}}}"#,
                serde_json::to_string(&format!("unknown action {other}"))?
            ),
        )),
    }
}

fn watch_route(query: &str, db: &str) -> anyhow::Result<Response> {
    let params = parse_query(query);
    let item_id = params
        .iter()
        .find(|(key, _)| key == "item_id")
        .and_then(|(_, value)| value.parse::<i64>().ok());
    let Some(item_id) = item_id else {
        return Ok(Response::json(
            400,
            r#"{"ok":false,"error":"item_id required"}"#,
        ));
    };
    let action = params
        .iter()
        .find(|(key, _)| key == "action")
        .map(|(_, value)| value.as_str())
        .unwrap_or("add");
    let notes = params
        .iter()
        .find(|(key, _)| key == "notes")
        .map(|(_, value)| value.clone());

    let mut store = Store::open(db)?;
    match action {
        "add" => {
            if !store.item_exists(item_id)? {
                return Ok(Response::json(
                    404,
                    format!(
                        r#"{{"ok":false,"item_id":{item_id},"error":"item is not in the local store yet — sync a keyword that includes it"}}"#
                    ),
                ));
            }
            store.upsert_watchlist_entry(item_id, notes.as_deref(), chrono::Utc::now())?;
            Ok(Response::json(
                200,
                format!(r#"{{"ok":true,"item_id":{item_id},"action":"add"}}"#),
            ))
        }
        "remove" => {
            let removed = store.remove_watchlist_entry(item_id)?;
            Ok(Response::json(
                200,
                format!(
                    r#"{{"ok":true,"item_id":{item_id},"action":"remove","removed":{removed}}}"#
                ),
            ))
        }
        other => Ok(Response::json(
            400,
            format!(
                r#"{{"ok":false,"error":{}}}"#,
                serde_json::to_string(&format!("unknown action {other}"))?
            ),
        )),
    }
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> anyhow::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    Ok(())
}

fn parse_query(raw: &str) -> Vec<(String, String)> {
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                    continue;
                }
                out.push(bytes[index]);
                index += 1;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn open_url(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    match std::process::Command::new(opener).arg(url).spawn() {
        Ok(_) => println!("opened {url} in your browser"),
        Err(err) => println!("could not launch a browser ({err}); open {url} manually"),
    }
}
