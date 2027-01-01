//! The three volume keys, and the shortcuts the user chose in the notch. They are claimed with
//! Windows' own function for that, nothing else that is typed comes by here.

use crate::{send, sound};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_VOLUME_DOWN,
    VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_APP, WM_HOTKEY,
};

/// Ids from here on are shortcuts, the ones before are the volume keys.
const FIRST: usize = 100;

/// Windows gives a key to a thread, so the one that listens has to claim it.
static THREAD: AtomicU32 = AtomicU32::new(0);
static NEXT: Mutex<Option<Wish>> = Mutex::new(None);

/// The new shortcuts, and who waits to hear which of them were taken.
type Wish = (Vec<Shortcut>, Sender<Vec<String>>);

struct Shortcut {
    name: String,
    mods: u32,
    key: u32,
}

/// Listens until the program ends.
pub fn listen() {
    let volume = [VK_VOLUME_MUTE, VK_VOLUME_DOWN, VK_VOLUME_UP];
    for (id, key) in volume.into_iter().enumerate() {
        let _ = unsafe { RegisterHotKey(None, id as i32, HOT_KEY_MODIFIERS(0), key.0.into()) };
    }
    THREAD.store(unsafe { GetCurrentThreadId() }, Relaxed);
    let mut all: Vec<Shortcut> = Vec::new();
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        match (message.message, message.wParam.0) {
            (WM_HOTKEY, id) if id < FIRST => sound::press(id),
            (WM_HOTKEY, id) => {
                if let Some(s) = all.get(id - FIRST) {
                    send(&format!("event: shortcut\ndata: {}\n\n", json!(s.name)));
                }
            }
            (WM_APP, _) => {
                let Some((new, answer)) = NEXT.lock().unwrap().take() else {
                    continue;
                };
                for id in 0..all.len() {
                    let _ = unsafe { UnregisterHotKey(None, (FIRST + id) as i32) };
                }
                all = new;
                let _ = answer.send(claim(&all));
            }
            _ => {}
        }
    }
}

/// Names of those that another program has already.
fn claim(all: &[Shortcut]) -> Vec<String> {
    let taken = all.iter().enumerate().filter(|(id, s)| {
        let mods = HOT_KEY_MODIFIERS(s.mods) | MOD_NOREPEAT;
        unsafe { RegisterHotKey(None, (FIRST + id) as i32, mods, s.key) }.is_err()
    });
    taken.map(|(_, s)| s.name.clone()).collect()
}

/// Takes the shortcuts in `wish` instead of the ones before.
pub fn change(wish: &Value) -> Value {
    let (answer, hear) = channel();
    *NEXT.lock().unwrap() = Some((read(wish), answer));
    let _ = unsafe { PostThreadMessageW(THREAD.load(Relaxed), WM_APP, WPARAM(0), LPARAM(0)) };
    let taken = hear.recv_timeout(Duration::from_secs(1));
    json!({ "taken": taken.unwrap_or_default() })
}

fn read(wish: &Value) -> Vec<Shortcut> {
    let all = wish["all"].as_array().into_iter().flatten();
    let all = all.filter_map(|s| {
        Some(Shortcut {
            name: s["name"].as_str()?.to_owned(),
            mods: s["mods"].as_u64()? as u32 & 15,
            key: u8::try_from(s["key"].as_u64()?).ok()?.into(),
        })
    });
    all.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_claimed_once_and_given_back() {
        std::thread::spawn(listen);
        while THREAD.load(Relaxed) == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        // Ctrl + Alt + Shift + F22, a key no keyboard has.
        let one = json!({ "name": "one", "mods": 7, "key": 0x85 });
        let two = json!({ "name": "two", "mods": 7, "key": 0x85 });
        let wish = json!({ "all": [one, two, { "name": "bad", "mods": 7, "key": 9999 }] });
        assert_eq!(change(&wish), json!({ "taken": ["two"] }));
        assert_eq!(change(&json!({ "all": [two] })), json!({ "taken": [] }));
    }
}
