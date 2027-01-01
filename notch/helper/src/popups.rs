//! Windows' own pop-ups. The notch shows new messages, so theirs are off while it is there. What a
//! program had before is kept in the registry, so it also comes back after a crash.

use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows_registry::{CURRENT_USER, Result};

const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const BEFORE: &str = r"Software\WinLoaf\PopUps";
const BANNER: &str = "ShowBanner";
/// Kept for a program that had no setting of its own.
const NONE: u32 = 2;

static REPLACED: AtomicBool = AtomicBool::new(false);

pub fn replace(wish: &Value) -> Value {
    let on = wish["on"].as_bool().unwrap_or(false);
    REPLACED.store(on, Relaxed);
    let done = if on {
        off(APPS, BEFORE)
    } else {
        back(APPS, BEFORE)
    };
    json!({ "done": done.is_ok() })
}

/// For programs that are new since the last time.
pub fn again() {
    if REPLACED.load(Relaxed) {
        let _ = off(APPS, BEFORE);
    }
}

pub fn restore() {
    let _ = back(APPS, BEFORE);
}

fn off(apps: &str, before: &str) -> Result<()> {
    let before = CURRENT_USER.create(before)?;
    for app in CURRENT_USER.open(apps)?.keys()? {
        // Windows' own warnings stay, a found virus must not be missed. And who switches one back
        // on in Windows' settings wants it, so each program is only changed once.
        if app.to_ascii_lowercase().starts_with("windows.") || before.get_u32(&app).is_ok() {
            continue;
        }
        let key = CURRENT_USER.create(format!(r"{apps}\{app}"))?;
        let was = key.get_u32(BANNER).unwrap_or(NONE);
        if was != 0 {
            before.set_u32(&app, was)?;
            key.set_u32(BANNER, 0)?;
        }
    }
    Ok(())
}

fn back(apps: &str, before: &str) -> Result<()> {
    let Ok(kept) = CURRENT_USER.open(before) else {
        return Ok(());
    };
    for (app, was) in kept.values()? {
        let was = u32::try_from(was).unwrap_or(NONE);
        let path = format!(r"{apps}\{app}");
        // Gone with its program, or changed by hand since.
        let Ok(key) = CURRENT_USER.options().read().write().open(path) else {
            continue;
        };
        if key.get_u32(BANNER) != Ok(0) {
            continue;
        }
        if was == NONE {
            key.remove_value(BANNER)?;
        } else {
            key.set_u32(BANNER, was)?;
        }
    }
    CURRENT_USER.remove_tree(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_comes_back() {
        const TEST: &str = r"Software\WinLoaf\Test";
        let (apps, before) = (&format!(r"{TEST}\Apps"), &format!(r"{TEST}\Before"));
        let _ = CURRENT_USER.remove_tree(TEST);
        let app = |name: &str| CURRENT_USER.create(format!(r"{apps}\{name}")).unwrap();
        let banner = |name: &str| app(name).get_u32(BANNER).ok();
        app("chat");
        app("mail").set_u32(BANNER, 1).unwrap();
        app("silent").set_u32(BANNER, 0).unwrap();
        app("Windows.Defender.SecurityCenter");

        off(apps, before).unwrap();
        assert_eq!((banner("chat"), banner("mail")), (Some(0), Some(0)));
        assert_eq!(banner("Windows.Defender.SecurityCenter"), None);

        // The helper crashed and starts again, there is a new program, and one was changed by hand.
        app("new");
        app("mail").set_u32(BANNER, 1).unwrap();
        off(apps, before).unwrap();
        assert_eq!((banner("new"), banner("mail")), (Some(0), Some(1)));

        back(apps, before).unwrap();
        assert_eq!((banner("chat"), banner("new")), (None, None));
        assert_eq!((banner("mail"), banner("silent")), (Some(1), Some(0)));
        assert!(CURRENT_USER.open(before).is_err());
        back(apps, before).unwrap();
        CURRENT_USER.remove_tree(TEST).unwrap();
    }
}
