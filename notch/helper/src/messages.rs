//! What a message can do. Seelen passes on the plain text of programs like Discord. Where a click
//! leads, the field for a reply and the buttons are in Windows' list of the program's messages,
//! until it takes them back. A click goes to the program the way Windows' own pop-up does it.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use windows::Data::Xml::Dom::{IXmlNode, XmlDocument};
use windows::UI::Notifications::ToastNotificationManager;
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_AppUserModel_ToastActivatorCLSID,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToGUID;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    GPS_DEFAULT, IPropertyStore, SHGetPropertyStoreFromParsingName,
};
use windows::core::{Error, GUID, HSTRING, PCWSTR, Result};

/// What the message of `app` with this text offers.
pub fn read(wish: &Value) -> Option<Value> {
    let app = wish["app"].as_str()?;
    let lines: Vec<_> = wish["lines"]
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect();
    let list = ToastNotificationManager::History().ok()?;
    let list = list.GetHistoryWithId(&app.into()).ok()?;
    let found = list.into_iter().find_map(|toast| {
        let xml = toast.Content().ok()?;
        let texts = nodes(&xml, "/toast/visual/binding//text");
        let texts: Vec<_> = texts.iter().filter_map(text).collect();
        // Windows tells Seelen the first two only.
        let mut both = texts.iter().map(|t| Some(t.as_str())).take(2);
        lines.iter().take(2).copied().eq(&mut both).then_some(xml)
    })?;
    let input = nodes(&found, "/toast/actions/input[@type='text']");
    let input = input
        .first()
        .map(|i| json!({ "id": get(i, "id"), "hint": get(i, "placeHolderContent") }));
    let buttons = nodes(&found, "/toast/actions/action");
    let buttons = buttons.iter().map(|b| {
        json!({ "name": get(b, "content"), "args": get(b, "arguments"), "sends": !get(b, "hint-inputId").is_empty() })
    });
    // The sender's face. Pictures from the web are not loaded.
    let picture = nodes(
        &found,
        "/toast/visual/binding/image[@placement='appLogoOverride']",
    );
    let picture = picture.first().map(|p| get(p, "src"));
    let picture = picture.filter(|p| p.starts_with("file:///"));
    Some(json!({
        "id": wish["id"],
        "picture": picture,
        "launch": nodes(&found, "/toast").first().map(|t| get(t, "launch")),
        "input": input,
        "buttons": buttons.collect::<Vec<_>>(),
    }))
}

fn nodes(xml: &XmlDocument, path: &str) -> Vec<IXmlNode> {
    let found = xml.SelectNodes(&path.into());
    found.map(|n| n.into_iter().collect()).unwrap_or_default()
}

/// Its text the way Seelen passes it on, or nothing if it is empty.
fn text(node: &IXmlNode) -> Option<String> {
    let text = node.InnerText().ok()?.to_string().replace("\r\n", "\n");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn get(node: &IXmlNode, name: &str) -> String {
    let value = || node.Attributes()?.GetNamedItem(&name.into())?.InnerText();
    value().map(|v| v.to_string()).unwrap_or_default()
}

/// Presses the message itself or one of its buttons. `inputs` is what was typed, by field.
pub fn press(wish: &Value) -> Result<()> {
    let text = |key: &str| HSTRING::from(wish[key].as_str().unwrap_or_default());
    let app = text("app");
    let typed: Vec<_> = wish["inputs"].as_object().into_iter().flatten().collect();
    let typed = typed.into_iter().map(|(key, value)| {
        (
            HSTRING::from(key),
            HSTRING::from(value.as_str().unwrap_or_default()),
        )
    });
    let typed: Vec<_> = typed.collect();
    let typed = typed
        .iter()
        .map(|(key, value)| NOTIFICATION_USER_INPUT_DATA {
            Key: PCWSTR(key.as_ptr()),
            Value: PCWSTR(value.as_ptr()),
        });
    let fields: Vec<_> = typed.collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let receiver = receiver(&app.to_string())?;
        let program: INotificationActivationCallback =
            CoCreateInstance(&receiver, None, CLSCTX_LOCAL_SERVER)?;
        program.Activate(&app, &text("args"), &fields)
    }
}

/// Who takes the clicks of a program. Its shortcut in the start menu says so. An old shortcut
/// beside it may say nothing.
fn receiver(app: &str) -> Result<GUID> {
    for place in ["APPDATA", "ProgramData"] {
        let Some(folder) = std::env::var_os(place) else {
            continue;
        };
        let menu = Path::new(&folder).join(r"Microsoft\Windows\Start Menu\Programs");
        if let Some(found) = shortcuts(&menu).iter().find_map(|s| receiver_of(s, app)) {
            return Ok(found);
        }
    }
    Err(Error::empty())
}

fn receiver_of(shortcut: &Path, app: &str) -> Option<GUID> {
    let path = HSTRING::from(shortcut.as_os_str());
    unsafe {
        let store: IPropertyStore =
            SHGetPropertyStoreFromParsingName(&path, None, GPS_DEFAULT).ok()?;
        if store.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string() != app {
            return None;
        }
        let receiver = store.GetValue(&PKEY_AppUserModel_ToastActivatorCLSID);
        // An empty entry reads as an id of zeros.
        let receiver = PropVariantToGUID(&receiver.ok()?).ok();
        receiver.filter(|id| *id != GUID::zeroed())
    }
}

fn shortcuts(folder: &Path) -> Vec<PathBuf> {
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let paths = inside.map(|entry| entry.path());
    paths
        .flat_map(|path| match path.extension() {
            Some(kind) if kind.eq_ignore_ascii_case("lnk") => vec![path],
            _ if path.is_dir() => shortcuts(&path),
            _ => vec![],
        })
        .collect()
}
