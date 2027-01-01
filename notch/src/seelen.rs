//! The parts of Seelen UI's messages the notch uses. Everything else in them is ignored.

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Copy, Default, PartialEq)]
#[serde(default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Monitor {
    pub id: String,
    pub rect: Rect,
    pub scale_factor: f64,
    pub is_primary: bool,
    pub brightness: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Window {
    pub monitor: String,
    pub is_iconic: bool,
    pub is_fullscreen: bool,
    pub last_foreground_at: i64,
    pub rect: Option<Rect>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub date_format: String,
    pub active_icon_packs: Vec<String>,
    /// Seconds between two readings of what the PC is doing.
    pub polling_interval: f64,
    pub by_widget: ByWidget,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ByWidget {
    #[serde(rename = "@winloaf/notch")]
    pub notch: Config,
    #[serde(rename = "@seelen/weg")]
    pub dock: Dock,
}

/// Milliseconds the dock waits before it comes and goes. The notch does the same.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Dock {
    pub delay_to_show: f64,
    pub delay_to_hide: f64,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            delay_to_show: 50.0,
            delay_to_hide: 200.0,
        }
    }
}

/// The notch's own page in Seelen's settings. Defaults match `web/metadata.yml`.
#[derive(Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    pub accent: String,
    pub card: String,
    /// When the notch tucks itself away: "covered", "always" or "never".
    pub hide: String,
    /// What the closed notch says beside the time: "date" or "load".
    pub beside: String,
    /// Windows' own pop-ups are off while the notch is there.
    pub replace: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            accent: "#dcc197".into(),
            card: "#0f0f0c".into(),
            hide: "covered".into(),
            beside: "date".into(),
            replace: true,
        }
    }
}

// ---- Music and volume ----

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub umid: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<String>,
    pub owner: Owner,
    pub playing: bool,
    pub default: bool,
    pub timeline: Timeline,
    pub available_controls: Controls,
}

/// Nanoseconds, and when the position was read in tenths of a microsecond since 1601.
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Timeline {
    pub end: f64,
    pub position: f64,
    pub last_updated_time: f64,
}

/// Milliseconds from 1601 to 1970.
const EPOCH: f64 = 11_644_473_600_000.0;

impl Player {
    /// Milliseconds, or nothing for a live stream.
    pub fn length(&self) -> Option<f64> {
        let length = self.timeline.end / 1e6;
        (length >= 1000.0).then_some(length)
    }

    /// Players only say where they are now and then. In between the clock goes on.
    pub fn position(&self, now: f64) -> f64 {
        let t = &self.timeline;
        let since = now - (t.last_updated_time / 1e4 - EPOCH);
        let moving = self.playing && t.last_updated_time > 0.0;
        let since = if moving { since.max(0.0) } else { 0.0 };
        (t.position / 1e6 + since).min(t.end / 1e6)
    }

    pub fn jump(&mut self, to: f64, now: f64) {
        self.timeline.position = to * 1e6;
        self.timeline.last_updated_time = (now + EPOCH) * 1e4;
    }
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Owner {
    pub name: String,
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Controls {
    pub previous: bool,
    pub next: bool,
    pub play: bool,
    pub pause: bool,
    pub toggle_play_pause: bool,
    pub seek: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub is_default_multimedia: bool,
    pub volume: f64,
    pub muted: bool,
    pub sessions: Vec<Session>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub instance_id: String,
    pub app_id: String,
    pub name: String,
    pub icon_path: Option<String>,
    pub is_system: bool,
    pub volume: f64,
    pub muted: bool,
}

/// One app on one output.
#[derive(Clone, Debug, PartialEq)]
pub struct AppVolume {
    pub device: String,
    /// Any session of the app: Seelen applies a change to all of them.
    pub session: String,
    pub app: String,
    pub name: String,
    pub path: Option<String>,
    pub level: f64,
    pub muted: bool,
}

/// The apps on the default output, then apps that only play somewhere else.
pub fn mixer(outputs: &[Device]) -> Vec<AppVolume> {
    let mut rows: Vec<AppVolume> = Vec::new();
    let (first, rest): (Vec<_>, Vec<_>) = outputs.iter().partition(|d| d.is_default_multimedia);
    for device in first.into_iter().chain(rest) {
        let mut here: Vec<AppVolume> = Vec::new();
        for s in &device.sessions {
            // Windows' own mixing process is not an app anyone set a volume for.
            let engine = s.app_id.contains("\\audiodg.exe");
            if engine || rows.iter().any(|r| r.app == s.app_id) {
                continue;
            }
            // Discord alone keeps about 90 sessions open, so they have to become one row.
            if let Some(row) = here.iter_mut().find(|r| r.app == s.app_id) {
                row.level = row.level.max(s.volume);
                row.muted &= s.muted;
                continue;
            }
            here.push(AppVolume {
                device: device.id.clone(),
                session: s.instance_id.clone(),
                app: s.app_id.clone(),
                name: if s.is_system {
                    "System sounds".into()
                } else {
                    s.name.clone()
                },
                path: s.icon_path.clone(),
                level: s.volume,
                muted: s.muted,
            });
        }
        here.sort_by_key(|r| r.name.to_lowercase());
        rows.append(&mut here);
    }
    rows
}

impl AppVolume {
    /// Whether this is the sound of `player`. Windows gives players and volumes different names.
    pub fn plays(&self, player: &Player) -> bool {
        let app = self.app.to_lowercase();
        let umid = player.umid.to_lowercase();
        let owner = player.owner.name.to_lowercase();
        if self.name.to_lowercase() == owner {
            return true;
        }
        if let Some(package) = app.strip_prefix("package:") {
            return umid.split('!').next() == Some(package);
        }
        let stem = umid.strip_suffix(".exe");
        app.split(['\\', '|']).any(|part| {
            let part = part.strip_suffix(".exe").unwrap_or(part);
            // "Opera GX Browser" lives in a folder called "opera gx".
            stem == Some(part) || (part.contains(' ') && owner.starts_with(part))
        })
    }
}

/// "Headset - Chat (Headset Virtual Audio Device)" repeats itself, "Speakers (Volt 1)" does not.
pub fn device_name(name: &str) -> &str {
    match name.split_once(" (") {
        Some((short, detail)) if detail.split(' ').next() == short.split(' ').next() => short,
        _ => name,
    }
}

// ---- Notifications, clipboard, tray, radios ----

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    pub id: u32,
    pub app_umid: String,
    pub app_name: String,
    pub date: i64,
    pub content: Toast,
    /// Its app took it back, only the notch still has it.
    #[serde(skip)]
    pub kept: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Focus {
    pub umid: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Toast {
    pub visual: Visual,
    #[serde(rename = "@launch")]
    pub launch: Option<String>,
    #[serde(rename = "@activationType")]
    pub activation: String,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Visual {
    pub binding: Binding,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Binding {
    #[serde(rename = "$value")]
    pub children: Vec<Child>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Child {
    pub text: Option<Text>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Text {
    #[serde(rename = "$value")]
    pub value: String,
}

impl Note {
    const REMINDER: &str = "winloaf.reminder";

    /// One of the notch's own. Windows does not know it, so it stays until it is dismissed.
    pub fn reminder(id: u32, date: i64, text: &str) -> Self {
        let text = Some(Text { value: text.into() });
        let children = vec![Child { text }];
        let visual = Visual {
            binding: Binding { children },
        };
        Self {
            id,
            app_umid: Self::REMINDER.into(),
            app_name: "Reminder".into(),
            date,
            content: Toast {
                visual,
                ..Toast::default()
            },
            kept: true,
        }
    }

    pub fn is_reminder(&self) -> bool {
        self.app_umid == Self::REMINDER
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        let texts = self.content.visual.binding.children.iter();
        texts.filter_map(|c| c.text.as_ref().map(|t| t.value.as_str()))
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Clipboard {
    pub history: Vec<Clip>,
    pub pinned_ids: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Clip {
    pub id: String,
    pub timestamp: i64,
    pub content: Copied,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Copied {
    pub text: Option<String>,
    pub web_link: Option<String>,
    pub bitmap: Option<String>,
    pub files: Option<Vec<String>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Text,
    Link,
    Picture,
    Files,
}

impl Copied {
    pub fn kind(&self) -> Kind {
        let text = self.text.as_deref().unwrap_or_default().trim();
        let link = ["http://", "https://"].iter().any(|s| text.starts_with(s));
        if self.files.as_ref().is_some_and(|f| !f.is_empty()) {
            Kind::Files
        } else if self.web_link.is_some() || (link && !text.contains(char::is_whitespace)) {
            Kind::Link
        } else if self.text.is_none() && self.bitmap.is_some() {
            Kind::Picture
        } else {
            Kind::Text
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TrayIcon {
    pub session_id: String,
    pub executable_path: String,
    pub guid: Option<String>,
    pub tooltip: String,
    pub icon_path: Option<String>,
    pub icon_image_hash: Option<String>,
    pub is_glyph: bool,
    pub is_visible: bool,
}

impl TrayIcon {
    /// Volume, network and battery already have a place in the notch.
    pub fn shown(&self) -> bool {
        const OWN: [&str; 3] = ["7820ae73-", "7820ae74-", "7820ae75-"];
        let guid = self.guid.as_deref().unwrap_or_default();
        self.is_visible && !OWN.iter().any(|own| guid.starts_with(own))
    }

    pub fn label(&self) -> &str {
        match self.tooltip.lines().next() {
            Some(line) if !line.trim().is_empty() => line,
            _ => stem(&self.executable_path),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Radio {
    pub kind: String,
    pub is_enabled: bool,
}

// ---- The helper ----

/// What the helper says by itself, and answers.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct News {
    /// It is there. The page says so too when it is gone.
    pub up: bool,
    /// The volume SteelSeries Sonar keeps for itself, while Windows' own stays at 100.
    pub volume: Option<Volume>,
    /// Somebody pressed a volume key.
    pub key: bool,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Volume {
    pub level: f64,
    pub muted: bool,
}

/// What a notification offers.
#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Details {
    pub id: u32,
    /// The sender's face, as `file:///C:/face.png`.
    pub picture: Option<String>,
    pub launch: Option<String>,
    pub input: Option<Field>,
    pub buttons: Vec<Button>,
}

/// Where a reply goes, and what it says while empty.
#[derive(Deserialize, Clone)]
pub struct Field {
    pub id: String,
    pub hint: String,
}

#[derive(Deserialize, Clone)]
pub struct Button {
    pub name: String,
    pub args: String,
    /// It sends what is in the field.
    pub sends: bool,
}

// ---- What the PC is doing ----

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Core {
    pub brand: String,
    pub usage: f64,
}

/// "AMD Ryzen 9 9900X 12-Core Processor" is "Ryzen 9 9900X".
pub fn short_name(name: &str) -> String {
    let name = name.split(" @").next().unwrap_or_default();
    let name = name.replace("(TM)", "").replace("(R)", "");
    let filler = ["AMD", "Intel", "NVIDIA", "CPU", "Processor"];
    let words = name.split_whitespace();
    let words = words.filter(|w| !filler.contains(w) && !w.ends_with("-Core"));
    words.collect::<Vec<_>>().join(" ")
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Memory {
    pub total: f64,
    pub free: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Gpu {
    pub name: String,
    pub usage: f64,
    pub dedicated_memory_total: f64,
    pub dedicated_memory_used: f64,
}

/// Bytes a second.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Adapter {
    pub received: f64,
    pub transmitted: f64,
}

// ---- App icons ----

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Pack {
    pub id: String,
    pub metadata: PackInfo,
    pub entries: Vec<Entry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PackInfo {
    pub path: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Entry {
    pub umid: Option<String>,
    pub path: Option<String>,
    pub icon: Option<Icon>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Icon {
    pub base: Option<String>,
    pub dark: Option<String>,
}

/// Where Seelen keeps the picture of each app.
#[derive(Default)]
pub struct Icons(HashMap<String, String>);

impl Icons {
    /// Later packs win, in the order the user switched them on.
    pub fn new(packs: &[Pack], active: &[String]) -> Self {
        let mut found = HashMap::new();
        let chosen = active
            .iter()
            .filter_map(|id| packs.iter().find(|p| p.id == *id));
        for pack in chosen {
            for entry in &pack.entries {
                let icon = entry.icon.as_ref();
                let Some(file) = icon.and_then(|i| i.dark.as_ref().or(i.base.as_ref())) else {
                    continue;
                };
                let url = asset(&format!("{}\\{file}", pack.metadata.path));
                if let Some(path) = &entry.path {
                    let path = path.to_lowercase();
                    // Apps move to a new folder on every update, so the file name counts too.
                    if let Some((_, exe)) = path.rsplit_once('\\')
                        && exe.ends_with(".exe")
                    {
                        found.insert(exe.to_owned(), url.clone());
                    }
                    found.insert(path, url.clone());
                }
                if let Some(umid) = &entry.umid {
                    found.insert(umid.to_lowercase(), url);
                }
            }
        }
        Self(found)
    }

    /// `app` is an app id or the path of its program.
    pub fn find(&self, app: &str) -> Option<&str> {
        let app = app.to_lowercase();
        let file = app.rsplit('\\').next().unwrap_or_default();
        let url = self.0.get(&app).or_else(|| self.0.get(file));
        url.map(String::as_str)
    }
}

/// The address a widget may load a local picture from.
pub fn asset(path: &str) -> String {
    let mut url = String::from("http://asset.localhost/");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// `C:\Apps\Player.exe` is "Player".
pub fn stem(path: &str) -> &str {
    let file = path.rsplit('\\').next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(app: &str, name: &str, volume: f64) -> Session {
        Session {
            instance_id: format!("{app}#{volume}"),
            app_id: app.into(),
            name: name.into(),
            volume,
            ..Default::default()
        }
    }

    fn player(umid: &str, owner: &str) -> Player {
        Player {
            umid: umid.into(),
            owner: Owner { name: owner.into() },
            ..Default::default()
        }
    }

    #[test]
    fn many_sessions_become_one_row_and_the_default_output_comes_first() {
        let chat = r"exe:c:\apps\chat\chat.exe|1";
        let mut quiet = session(chat, "Chat", 0.2);
        quiet.muted = true;
        let outputs = [
            Device {
                id: "other".into(),
                sessions: vec![
                    session(chat, "Chat", 0.9),
                    session(r"exe:c:\apps\browser\browser.exe|2", "Browser", 0.5),
                    session(r"exe:c:\windows\system32\audiodg.exe|3", "Engine", 1.0),
                ],
                ..Default::default()
            },
            Device {
                id: "main".into(),
                is_default_multimedia: true,
                sessions: vec![quiet, session(chat, "Chat", 0.4)],
                ..Default::default()
            },
        ];
        let rows = mixer(&outputs);
        let names: Vec<_> = rows.iter().map(|r| (&*r.name, &*r.device)).collect();
        assert_eq!(names, [("Chat", "main"), ("Browser", "other")]);
        assert_eq!(rows[0].level, 0.4);
        assert!(!rows[0].muted, "muted only when every session is");
    }

    #[test]
    fn a_player_finds_its_own_volume_and_nobody_elses() {
        let row = |app: &str, name: &str| AppVolume {
            device: String::new(),
            session: String::new(),
            app: app.into(),
            name: name.into(),
            path: None,
            level: 1.0,
            muted: false,
        };
        let tunes = player("tunes.exe", "Tunes");
        assert!(row(r"exe:c:\apps\tunes\tunes.exe|1", "Tunes").plays(&tunes));
        // A helper that makes the sound for it.
        assert!(row(r"exe:c:\data\tunes\engine\engine.exe|2", "engine").plays(&tunes));
        assert!(!row(r"exe:c:\apps\chat\chat.exe|3", "Chat").plays(&tunes));

        let browser = player("OperaSoftware.OperaGXWebBrowser.1", "Opera GX Browser");
        assert!(row(r"exe:c:\programs\opera gx\opera.exe|4", "Opera GX Internet").plays(&browser));
        assert!(!row(r"exe:c:\program files\chat\chat.exe|5", "Chat").plays(&browser));

        let store = player("Maker.Music_abc123!App", "Music");
        assert!(row("package:maker.music_abc123", "Player").plays(&store));
        assert!(!row("package:maker.mail_abc123", "Mail").plays(&store));
    }

    #[test]
    fn device_names_lose_only_a_repeated_part() {
        let long = "Headset - Chat (Headset Virtual Audio Device)";
        assert_eq!(device_name(long), "Headset - Chat");
        assert_eq!(device_name("Speakers (Volt 1)"), "Speakers (Volt 1)");
    }

    #[test]
    fn copies_are_sorted_by_what_they_are() {
        let text = |t: &str| Copied {
            text: Some(t.into()),
            ..Default::default()
        };
        assert_eq!(text("https://example.com/a").kind(), Kind::Link);
        assert_eq!(text("see https://example.com").kind(), Kind::Text);
        assert_eq!(text("https://example.com is down").kind(), Kind::Text);
        let picture = Copied {
            bitmap: Some("AAAA".into()),
            ..Default::default()
        };
        assert_eq!(picture.kind(), Kind::Picture);
    }

    #[test]
    fn icons_survive_an_app_update_and_paths_are_escaped() {
        let pack = Pack {
            id: "system".into(),
            metadata: PackInfo {
                path: r"C:\Icons & more".into(),
            },
            entries: vec![Entry {
                umid: Some("Chat.App".into()),
                path: Some(r"C:\Apps\Chat-1\Chat.exe".into()),
                icon: Some(Icon {
                    base: Some("chat.webp".into()),
                    dark: None,
                }),
            }],
        };
        let icons = Icons::new(&[pack], &["system".into()]);
        let url = "http://asset.localhost/C%3A%5CIcons%20%26%20more%5Cchat.webp";
        assert_eq!(icons.find("chat.app"), Some(url));
        assert_eq!(icons.find(r"c:\apps\chat-2\chat.exe"), Some(url));
        assert_eq!(icons.find("Other.App"), None);
    }
}
