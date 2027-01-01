//! Installing and removing the notch itself.

use crate::{seelen, settings};
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

const HELPER: &str = "winloaf-helper.exe";
const HELPER_FILE: &[u8] = include_bytes!("../../helper/target/release/winloaf-helper.exe");
const PAGE: &str = include_str!("../../dist/index.js");
const STYLE: &[u8] = include_bytes!("../../dist/index.css");
const ABOUT: &[u8] = include_bytes!("../../dist/metadata.yml");

/// Seelen's own folder, which also its Store package uses as it is.
fn data() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("com.seelen.seelen-ui")
}

const FOLDER: &str = "winloaf-notch";

fn widgets() -> PathBuf {
    data().join("widgets")
}

fn widget() -> PathBuf {
    widgets().join(FOLDER)
}

/// Every folder with a notch in it, whatever its name. Seelen loads them all at once, and the one
/// that is done last wins.
fn copies(widgets: &Path) -> Vec<PathBuf> {
    let folders = fs::read_dir(widgets).into_iter().flatten().flatten();
    let notch = |folder: &PathBuf| {
        let about = fs::read_to_string(folder.join("metadata.yml")).unwrap_or_default();
        let id = about
            .trim_start_matches('\u{feff}')
            .lines()
            .find_map(|line| line.strip_prefix("id:"));
        id.is_some_and(|id| id.trim().trim_matches(['"', '\'']) == "@winloaf/notch")
    };
    folders.map(|f| f.path()).filter(notch).collect()
}

/// Those that were put somewhere else by hand.
fn older(widgets: &Path) -> Vec<PathBuf> {
    let mut all = copies(widgets);
    all.retain(|f| {
        !f.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(FOLDER))
    });
    all
}

pub fn has_older() -> bool {
    !older(&widgets()).is_empty()
}

/// What Seelen's settings were before the notch.
fn before() -> PathBuf {
    seelen::local_data().join(r"WinLoaf\before.json")
}

pub fn installed() -> bool {
    !copies(&widgets()).is_empty()
}

pub fn install(say: &dyn Fn(&str)) -> Result<(), String> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if seelen::find().is_none() {
        seelen::install(say)?;
    }
    let seelen = seelen::find().ok_or("Seelen UI is not there after installing it.")?;
    say("Closing Seelen UI for a moment");
    seelen::quit(&seelen)?;
    say("Adding the notch");
    let done = copy().and_then(|()| turn_on());
    // The desktop comes back, whatever went wrong.
    let started = seelen::start(&seelen, say);
    done.map_err(|e| format!("The notch could not be added. {e}"))?;
    started.map_err(|e| format!("The notch is in place. {e}"))?;
    wait_for_helper(say)
}

/// What the user told Seelen UI about the notch opening files, if it asked already. The notch
/// starts its helper that way.
pub fn may_open_files() -> Option<bool> {
    let all = read(&data().join("permissions.json")).ok()?;
    match all["@winloaf/notch"]["open_file"].as_str()? {
        "allowed" => Some(true),
        "denied" => Some(false),
        _ => None,
    }
}

fn wait_for_helper(say: &dyn Fn(&str)) -> Result<(), String> {
    say(if may_open_files().is_none() {
        "Seelen UI asks if the notch may open files. Please say yes, that starts its helper"
    } else {
        "Starting the helper"
    });
    // Two minutes to find the question and read it.
    for _ in 0..240 {
        if !seelen::running(HELPER).is_empty() {
            return Ok(());
        }
        if may_open_files() == Some(false) {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err("The notch is in place, but its helper is not running. Night light, shortcuts and the buttons of messages need it.\n\nOpen Seelen UI's settings, go to Security, and let WinLoaf Notch open files.".into())
}

pub fn remove(say: &dyn Fn(&str)) -> Result<(), String> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let seelen = seelen::find();
    if let Some(seelen) = &seelen {
        say("Closing Seelen UI for a moment");
        seelen::quit(seelen)?;
    }
    // It gives the pop-ups back before it ends by itself.
    say("Turning the other programs' pop-ups back on, about 20 seconds");
    seelen::wait_for_end(&[HELPER], 40);
    say("Removing the notch");
    let done = put_back().and_then(|()| delete(copies(&widgets())));
    let started = seelen.map_or(Ok(()), |seelen| seelen::start(&seelen, say));
    done.map_err(|e| format!("The notch could not be removed. {e}"))?;
    started
}

fn delete(folders: Vec<PathBuf>) -> io::Result<()> {
    folders.iter().try_for_each(fs::remove_dir_all)
}

fn copy() -> io::Result<()> {
    let folder = widget();
    seelen::end(HELPER);
    delete(older(&widgets()))?;
    fs::create_dir_all(&folder)?;
    // Windows can hold on to the file of an ended program for a moment.
    let mut tries = 0;
    while let Err(e) = fs::write(folder.join(HELPER), HELPER_FILE) {
        tries += 1;
        if tries == 20 {
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    fs::write(folder.join("index.css"), STYLE)?;
    fs::write(folder.join("metadata.yml"), ABOUT)?;
    // A new secret each time. Only the notch and its helper know it.
    let mut key = [0u8; 16];
    let made = unsafe { BCryptGenRandom(None, &mut key, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    made.ok().map_err(io::Error::other)?;
    let key: String = key.iter().map(|b| format!("{b:02x}")).collect();
    fs::write(folder.join("index.js"), PAGE.replace("__KEY__", &key))?;
    fs::write(folder.join("helper.key"), key)
}

fn read(path: &Path) -> io::Result<Value> {
    match fs::read(path) {
        // One that cannot be read is never replaced with an empty one.
        Ok(text) => serde_json::from_slice(&text).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e),
    }
}

/// All of it or nothing.
fn write(path: &Path, value: &Value) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, serde_json::to_vec_pretty(value)?)?;
    fs::rename(new, path)
}

fn turn_on() -> io::Result<()> {
    let path = data().join("settings.json");
    let mut all = read(&path)?;
    let old = settings::turn_on(&mut all);
    // An update finds the notch's own changes, the ones from before it count.
    if !before().exists() {
        fs::create_dir_all(before().parent().unwrap_or(Path::new(".")))?;
        write(&before(), &old)?;
        if path.exists() {
            fs::copy(&path, data().join("settings.before-notch.json"))?;
        }
    }
    write(&path, &all)
}

fn put_back() -> io::Result<()> {
    let path = data().join("settings.json");
    let (mut all, old) = (read(&path)?, read(&before())?);
    settings::put_back(&mut all, &old);
    write(&path, &all)?;
    match fs::remove_file(before()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_notch_is_found_whatever_its_folder_is_called() {
        let widgets = std::env::temp_dir().join("winloaf-setup-widgets");
        let _ = fs::remove_dir_all(&widgets);
        for (folder, about) in [
            ("WinLoaf-Notch", "id: \"@winloaf/notch\"\n"),
            ("dist", "\u{feff}id: '@winloaf/notch'\r\nmetadata:\r\n"),
            (
                "clock",
                "id: \"@somebody/clock\"\ndescription: like @winloaf/notch\n",
            ),
        ] {
            fs::create_dir_all(widgets.join(folder)).unwrap();
            fs::write(widgets.join(folder).join("metadata.yml"), about).unwrap();
        }
        fs::create_dir_all(widgets.join("empty")).unwrap();
        assert_eq!(copies(&widgets).len(), 2);
        assert_eq!(older(&widgets), [widgets.join("dist")]);
        delete(older(&widgets)).unwrap();
        assert!(widgets.join("clock").exists() && widgets.join("WinLoaf-Notch").exists());
        assert!(!widgets.join("dist").exists());
        let _ = fs::remove_dir_all(&widgets);
        assert!(copies(&widgets).is_empty());
    }
}
