//! What the notch cannot do from inside Seelen. The notch starts it, and it ends when the last
//! notch is gone. It listens on this PC only and answers nobody but the notch.
#![windows_subsystem = "windows"]

mod folder;
mod keys;
mod messages;
mod night;
mod popups;
mod sound;

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::thread::{sleep, spawn};
use std::time::Duration;

const PORT: u16 = 47613;
/// Where Seelen shows its widgets.
const ORIGIN: &str = "http://tauri.localhost";

/// The notches that want to hear news, one per monitor.
static NOTCHES: Mutex<Vec<TcpStream>> = Mutex::new(Vec::new());

fn main() {
    // Every notch starts one. Whoever comes second finds the door taken and leaves.
    let Ok(door) = TcpListener::bind(("127.0.0.1", PORT)) else {
        return;
    };
    let Some(key) = key() else { return };
    spawn(move || {
        for guest in door.incoming().flatten() {
            let key = key.clone();
            spawn(move || serve(guest, &key));
        }
    });
    spawn(leave_when_alone);
    keys::listen();
}

/// The install script puts the same random key here and into the notch.
fn key() -> Option<String> {
    let file = std::env::current_exe().ok()?.with_file_name("helper.key");
    let key = std::fs::read_to_string(file).ok()?.trim().to_owned();
    (key.len() >= 32).then_some(key)
}

fn leave_when_alone() {
    let (mut alone, mut round) = (0, 0_u32);
    while alone < 3 {
        sleep(Duration::from_secs(5));
        round += 1;
        if round.is_multiple_of(12) {
            popups::again();
        }
        // Nobody reads it, but writing is how a closed connection shows.
        send(":\n\n");
        let nobody = NOTCHES.lock().unwrap().is_empty();
        alone = if nobody { alone + 1 } else { 0 };
    }
    popups::restore();
    std::process::exit(0);
}

fn send(text: &str) {
    let mut notches = NOTCHES.lock().unwrap();
    notches.retain_mut(|n| n.write_all(text.as_bytes()).is_ok());
}

/// Tells every notch.
fn tell(news: &Value) {
    send(&format!("data: {news}\n\n"));
}

struct Request {
    path: String,
    origin: String,
    body: Value,
}

fn read(guest: &TcpStream) -> Option<Request> {
    let mut input = BufReader::new(guest.take(64 * 1024));
    let mut line = String::new();
    input.read_line(&mut line).ok()?;
    let path = line.split(' ').nth(1)?.to_owned();
    let (mut origin, mut length) = (String::new(), 0);
    loop {
        line.clear();
        input.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "origin" => origin = value.trim().to_owned(),
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; std::cmp::min(length, 32 * 1024)];
    input.read_exact(&mut body).ok()?;
    let body = serde_json::from_slice(&body).unwrap_or_default();
    Some(Request { path, origin, body })
}

fn serve(mut guest: TcpStream, key: &str) {
    let patience = Some(Duration::from_secs(3));
    let _ = guest.set_read_timeout(patience);
    let _ = guest.set_write_timeout(patience);
    let Some(request) = read(&guest) else { return };
    let path = request.path.strip_prefix('/').unwrap_or_default();
    // The key keeps other programs out, the origin other pages.
    let what = match path.split_once('/') {
        Some((k, what)) if k == key && request.origin == ORIGIN => what,
        _ => {
            let _ = guest.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return;
        }
    };
    let head = |kind: &str| {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: {ORIGIN}\r\n"
        )
    };
    if what == "news" {
        let first = json!({ "up": true, "volume": sound::level() });
        let hello = format!("{}\r\ndata: {first}\n\n", head("text/event-stream"));
        if guest.write_all(hello.as_bytes()).is_ok() {
            NOTCHES.lock().unwrap().push(guest);
        }
        return;
    }
    let answer = match what {
        "volume" => json!({ "up": true, "volume": sound::change(&request.body) }),
        "beat" => sound::follow(&request.body),
        "message" => messages::read(&request.body).unwrap_or_default(),
        "press" => match messages::press(&request.body) {
            Ok(()) => json!({ "done": true }),
            Err(why) => json!({ "done": false, "why": why.to_string() }),
        },
        "night" => json!(night::change(&request.body)),
        "replace" => popups::replace(&request.body),
        "shortcuts" => keys::change(&request.body),
        "folder" => json!({ "opened": folder::pick(request.body["of"].as_str().unwrap_or("")) }),
        _ => Value::Null,
    };
    let text = answer.to_string();
    let head = head("application/json");
    let _ = write!(guest, "{head}Content-Length: {}\r\n\r\n{text}", text.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    /// What a guest with this path and origin hears.
    fn ask(path: &str, origin: &str) -> String {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut guest = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        write!(
            guest,
            "POST {path} HTTP/1.1\r\nOrigin: {origin}\r\nContent-Length: 2\r\n\r\n{{}}"
        )
        .unwrap();
        serve(door.accept().unwrap().0, KEY);
        let mut answer = String::new();
        guest.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn answers_nobody_but_the_notch() {
        let path = format!("/{KEY}/something");
        let answer = ask(&path, ORIGIN);
        assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("null"));
        for (path, origin) in [
            (path.as_str(), "https://example.com"),
            (path.as_str(), "http://tauri.localhost.example.com"),
            (path.as_str(), ""),
            ("/0123456789abcdef/something", ORIGIN),
            ("//something", ORIGIN),
            ("/something", ORIGIN),
            ("", ORIGIN),
        ] {
            assert!(!ask(path, origin).contains("200"), "{path} from {origin}");
        }
    }
}
