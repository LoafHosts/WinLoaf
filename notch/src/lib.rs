//! WinLoaf's notch, a top bar for Seelen UI. The page it runs in only paints and passes
//! messages along. Every decision is made here.

mod calendar;
mod keys;
mod seelen;
mod view;

use calendar::Reminder;
use keys::Shortcut;
use seelen::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Sizes in page pixels. The page gets those of the closed notch from here. The card's are also
/// in `web/notch.css`.
const PILL: (f64, f64) = (186.0, 32.0);
/// Its width with the load of the PC in it.
const WIDE: f64 = 274.0;
/// A notification that just came, and what it grows by for a reply and for buttons.
const ALERT: (f64, f64) = (372.0, 64.0);
const REPLY: f64 = 42.0;
const BUTTONS: f64 = 44.0;
/// A song that just started.
const SONG: (f64, f64) = (290.0, 48.0);
/// The cover and the beat, and a muted microphone beside them.
const MINI: (f64, f64) = (78.0, 28.0);
const MIC: f64 = 22.0;
/// A muted microphone alone.
const BADGE: (f64, f64) = (34.0, 21.0);
const CARD: f64 = 734.0;
/// Between the top of the screen and the open card.
const GAP: f64 = 9.0;
/// The window is as large as the card can get. Clicks fall through it while closed.
const WINDOW: (f64, f64) = (790.0, 480.0);
/// Kept free at the top of the screen if the notch should never tuck away.
const ROOM: f64 = 34.0;
/// How close to the top the pointer has to be to call a tucked notch.
const EDGE: f64 = 6.0;

const SECOND: f64 = 1000.0;
const MINUTE: f64 = 60.0 * SECOND;
/// A notification gone sooner than this was taken back by its app, not read.
const TAKEN_BACK: f64 = 20.0 * SECOND;
/// How long a new one stays out, unless the pointer is on it.
const PEEK: f64 = 5.0 * SECOND;
/// Between two songs players stop or leave for a blink. This long the last one stays.
const BREATH: f64 = 1.5 * SECOND;
/// How long the pointer has to rest on what shows by itself. The way to a window's tabs leads
/// over it.
const REST: f64 = 0.25 * SECOND;
/// How long the closed notch shows a new volume.
const LEVEL: f64 = 1.6 * SECOND;
/// How long the notch takes to get out of sight.
const AWAY: f64 = 0.25 * SECOND;
/// How long the notifications have to be on screen to count as seen.
const LOOK: f64 = 0.8 * SECOND;
/// How long a switch waits for Windows to say that it changed.
const SETTLE: f64 = 2.0 * SECOND;
/// How long a card that was opened with a shortcut waits for the pointer.
const CALLED: f64 = 8.0 * SECOND;
/// What a mouse wheel reports for one click of it. A touchpad sends crumbs.
const CLICK: f64 = 120.0;

#[derive(Deserialize)]
pub struct Message {
    /// Milliseconds since 1970, and the minutes local time is ahead of it.
    now: f64,
    zone: f64,
    msg: Msg,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Msg {
    Start {
        monitor: String,
        saved: HashMap<String, String>,
    },
    /// An event from Seelen, or the answer to a call.
    Data {
        event: String,
        payload: Box<RawValue>,
    },
    Timer(String),
    /// A call did not work. This is where its answer would have gone.
    Failed(String),
    /// Another monitor's notch saved something.
    Saved {
        key: String,
        value: String,
    },
    Ui {
        act: String,
        #[serde(default)]
        arg: String,
        #[serde(default)]
        value: f64,
        /// What was typed.
        #[serde(default)]
        text: String,
    },
    /// How tall the card's content is.
    Height(f64),
    /// Where the window went.
    Moved(f64, f64),
}

/// What the page should do.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Do {
    /// Run a Seelen command. With a `reply`, the answer comes back as that event.
    Call {
        cmd: &'static str,
        args: Value,
        reply: &'static str,
    },
    /// Ask the helper for something.
    Helper {
        what: &'static str,
        body: Value,
        reply: &'static str,
    },
    Listen(&'static str),
    Unlisten(&'static str),
    /// A new timer replaces the one with the same name.
    After {
        name: &'static str,
        ms: f64,
    },
    Save {
        key: &'static str,
        value: String,
    },
    /// Let clicks through to the windows below.
    Ghost(bool),
    Show(bool),
    Beep,
    Log(String),
    Paint(String),
}

fn call(cmd: &'static str, args: Value) -> Do {
    ask(cmd, args, "")
}

fn ask(cmd: &'static str, args: Value, reply: &'static str) -> Do {
    Do::Call { cmd, args, reply }
}

fn help(what: &'static str, body: Value, reply: &'static str) -> Do {
    Do::Helper { what, body, reply }
}

/// `body` holds the wished volume. Without one it only says how loud it is.
fn sonar(body: Value) -> Do {
    help("volume", body, "helper")
}

/// What the closed notch shows, the most important first.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Face {
    /// A notification that just came.
    Alert,
    /// A new volume.
    Level,
    /// A new song.
    Song,
    /// The time and what goes with it.
    Clock,
    /// What plays, over a window.
    Mini,
    /// A muted microphone, over a window.
    Badge,
    /// Nothing. It waits above the screen.
    Tucked,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Tab {
    #[default]
    Music,
    Notifications,
    Controls,
    Mixer,
    System,
    Tray,
    Clipboard,
    Capture,
    Timer,
    Keys,
    /// Behind the date, not among the tabs.
    Calendar,
}

const TABS: [(Tab, &str); 10] = [
    (Tab::Music, "Music"),
    (Tab::Notifications, "Notifications"),
    (Tab::Controls, "Controls"),
    (Tab::Mixer, "Mixer"),
    (Tab::System, "System"),
    (Tab::Tray, "Tray"),
    (Tab::Clipboard, "Clipboard"),
    (Tab::Capture, "Capture"),
    (Tab::Timer, "Timer"),
    (Tab::Keys, "Shortcuts"),
];

type Source = (&'static str, &'static str);

/// Events the closed notch needs, each with the command that gives its first value.
const ALWAYS: [Source; 14] = [
    ("settings-changed", "state_get_settings"),
    ("system::monitors-changed", "get_connected_monitors"),
    ("global-mouse-move", "get_mouse_position"),
    ("media-sessions", "get_media_sessions"),
    ("notifications", "get_notifications"),
    ("notifications::mode-changed", "get_notifications_mode"),
    ("user::windows-changed", "get_user_app_windows"),
    ("global-focus-changed", "get_focused_app"),
    ("icon-packs", "state_get_icon_packs"),
    ("media::devices", "get_media_devices"),
    // So the lines are there when the tab opens. Seelen measures every few seconds anyway.
    ("system::cores-changed", "get_system_cores"),
    ("system::gpus-changed", "get_system_gpus"),
    ("system::memory-changed", "get_system_memory"),
    ("system::network-changed", "get_system_network"),
];
const COPIES: Source = ("clipboard::data-changed", "clipboard_get_data");

impl Tab {
    /// Only listened to while the tab is on screen.
    fn needs(self) -> &'static [Source] {
        match self {
            Tab::Controls => &[
                ("radio::changed", "get_radios"),
                ("dark-mode-changed", "get_system_dark_mode"),
            ],
            Tab::Tray => &[("system-tray::changed", "get_system_tray_icons")],
            Tab::Clipboard => &[COPIES],
            _ => &[],
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
struct Countdown {
    /// When it ends, or 0.
    end: f64,
    /// What is left of a paused one, or 0.
    left: f64,
    total: f64,
}

impl Countdown {
    fn left(&self, now: f64) -> f64 {
        if self.left > 0.0 {
            self.left
        } else {
            (self.end - now).max(0.0)
        }
    }

    fn running(&self) -> bool {
        self.end > 0.0 && self.left == 0.0
    }
}

/// A switch that was pressed. It shows what is wanted right away. Only one change is on its way at a
/// time, so they cannot overtake each other or pile up, and the last press is the one that stays.
struct Switch {
    wanted: bool,
    sent: bool,
    at: f64,
}

/// One tile of the System tab.
#[derive(Default)]
struct Meter {
    say: String,
    detail: String,
    /// Beside the tile's name.
    extra: String,
    past: Vec<f64>,
    /// How many readings there were. A new one sets the line moving.
    count: u32,
}

impl Meter {
    /// Readings that fit on a tile.
    const SPAN: usize = 40;

    fn add(&mut self, value: f64, say: String, detail: String) {
        // Two more than fit: one on its way in, one on its way out.
        if self.past.len() == Self::SPAN + 2 {
            self.past.remove(0);
        }
        self.past.push(value);
        self.count += 1;
        (self.say, self.detail) = (say, detail);
    }
}

#[derive(Default)]
pub struct App {
    now: f64,
    zone: f64,
    monitor: String,
    monitors: Vec<Monitor>,
    config: Option<Config>,
    dock: Dock,
    /// 12-hour clock, taken from Seelen's own date format.
    half_day: bool,

    ready: bool,
    /// A fullscreen program is in front.
    hidden: bool,
    /// The window is on screen.
    shown: bool,
    /// A window is where the closed notch would be.
    covered: bool,
    /// The pointer called the notch, and is still at the top.
    near: bool,
    at_edge: bool,
    open: bool,
    inside: bool,
    /// At the very top, over something that shows by itself.
    above: bool,
    /// Clicks land on the notch instead of falling through it.
    solid: bool,
    dragging: bool,
    height: f64,
    tab: Tab,
    /// The tab before was further right.
    back: bool,
    /// How far the wheel turned since the last tab, and when.
    wheel: (f64, f64),
    listening: Vec<Source>,
    /// Sliders being moved. Late echoes of older values must not pull them back.
    held: HashMap<String, (f64, f64)>,
    /// By what they switch, like "dark" or "radio WiFi".
    switches: HashMap<String, Switch>,

    players: Vec<Player>,
    source: String,
    inputs: Vec<Device>,
    outputs: Vec<Device>,
    sonar: Option<Volume>,
    /// Until when the closed notch shows the volume.
    level: f64,
    /// Player and title of the last song, and until when it is announced.
    heard: (String, String),
    song: f64,
    /// What played until a blink ago, and until when it still counts.
    last: Option<(Player, f64)>,
    /// One of the volumes of what plays, for the beat.
    beat: String,
    /// The helper is there.
    helper: bool,
    /// Where the time bar was dragged to, in seconds.
    seeking: Option<f64>,
    /// Until when a changed volume is the doing of a notch, which shows it already.
    own: f64,

    notes: Vec<Note>,
    /// Notifications the user is finished with.
    done: HashSet<u32>,
    /// App id of the program in front.
    front: String,
    seen: f64,
    show_text: bool,
    /// Windows' "Do not disturb".
    quiet: bool,
    /// Id of the one that just came, while the closed notch shows it.
    alert: u32,
    /// App whose notification was clicked.
    opened: String,
    /// What the notifications offer, by id.
    details: HashMap<u32, Details>,
    /// Something is being typed into the notch.
    typing: bool,
    /// Row of the list that is open for a reply.
    replying: u32,
    /// Notification whose reply is on its way, and the one whose reply did not get there.
    sending: u32,
    failed: u32,

    radios: Vec<Radio>,
    dark: bool,
    night: bool,
    tray: Vec<TrayIcon>,
    cpu: Meter,
    gpu: Meter,
    memory: Meter,
    network: Meter,
    /// Seconds between two readings.
    pace: f64,

    copies: Clipboard,
    keep_copies: bool,
    kind: Option<Kind>,
    copied: (String, f64),

    packs: Vec<Pack>,
    active_packs: Vec<String>,
    icons: Icons,
    asked: HashSet<String>,

    timer: Countdown,
    rang: f64,

    reminders: Vec<Reminder>,
    /// Those that came out here.
    rung: HashSet<u32>,
    shortcuts: BTreeMap<String, Shortcut>,
    /// Those another program has already.
    taken: HashSet<String>,
    pointer: (f64, f64),
    /// Opened with a shortcut, and the pointer was not on it yet.
    by_key: bool,
    /// What the calendar shows.
    month: i64,
    day: i64,
}

impl App {
    pub fn handle(&mut self, message: Message) -> Vec<Do> {
        self.now = message.now;
        self.zone = message.zone;
        let mut todo = self.take(message.msg);
        todo.extend(self.settle());
        // In one place, because a see-through window that stays solid would swallow every click.
        let solid = self.open || (self.inside && self.alert().is_some());
        if solid != self.solid {
            self.solid = solid;
            todo.insert(0, Do::Ghost(!solid));
        }
        // Like any other volume display, it also comes over a fullscreen program.
        let shown = self.ready && (!self.hidden || self.now < self.level + AWAY);
        if shown != self.shown {
            self.shown = shown;
            todo.push(Do::Show(shown));
        }
        todo
    }

    fn take(&mut self, msg: Msg) -> Vec<Do> {
        match msg {
            Msg::Start { monitor, saved } => {
                self.monitor = monitor;
                // Only what arrives from now on is news.
                self.seen = self.now;
                for (key, value) in &saved {
                    self.load(key, value);
                }
                let mut todo = self.tune();
                todo.extend(self.tick());
                todo
            }
            Msg::Data { event, payload } => self
                .data(&event, payload.get())
                // The content stays out of the log, it can be private.
                .unwrap_or_else(|_| vec![Do::Log(format!("could not read {event}"))]),
            Msg::Timer(name) => self.timer(&name),
            // Not every app can be told which notification was clicked. Then it only opens.
            Msg::Failed(what) if what == "opened" => {
                let path = format!("shell:AppsFolder\\{}", self.opened);
                vec![call("open_file", json!({ "path": path }))]
            }
            // The text stays in its field.
            Msg::Failed(what) if what == "replied" => {
                self.failed = self.sending;
                vec![]
            }
            // No helper. The folders can still be changed by hand.
            Msg::Failed(what) if what == "folder" => self.act("snipping-tool", "", 0.0),
            Msg::Failed(what) if what == "night-light" => {
                self.switches.remove("night");
                vec![]
            }
            Msg::Failed(_) => vec![],
            Msg::Saved { key, value } => {
                self.load(&key, &value);
                let mut todo = self.tune();
                todo.extend(self.tick());
                todo
            }
            Msg::Ui { act, arg, text, .. } if act == "reply" => self.reply(&arg, &text),
            Msg::Ui { act, arg, text, .. } if act == "remind" => self.write_down(&arg, &text),
            Msg::Ui {
                act,
                arg,
                value,
                text,
            } if act == "bind" => self.bind(&arg, value, &text),
            Msg::Ui {
                act, arg, value, ..
            } => self.act(&act, &arg, value),
            Msg::Height(height) => {
                self.height = height.clamp(0.0, WINDOW.1 - GAP - 16.0);
                vec![]
            }
            // Windows pushes it down when another bar reserves the top of the screen.
            Msg::Moved(x, y) => match self.home() {
                Some([left, top, ..]) if self.ready && (left, top) != (x, y) => self.place(),
                _ => vec![],
            },
        }
    }

    fn load(&mut self, key: &str, value: &str) {
        match key {
            "timer" => self.timer = serde_json::from_str(value).unwrap_or_default(),
            "seen" => self.seen = value.parse().unwrap_or(self.seen),
            "showText" => self.show_text = value == "1",
            "keepCopies" => self.keep_copies = value == "1",
            "shortcuts" => self.shortcuts = serde_json::from_str(value).unwrap_or_default(),
            "reminders" => self.reminders = serde_json::from_str(value).unwrap_or_default(),
            "own" => self.own = self.now + SECOND,
            "done" => {
                self.done
                    .extend(value.split(',').filter_map(|id| id.parse::<u32>().ok()));
                self.notes
                    .retain(|n| !(n.kept && self.done.contains(&n.id)));
            }
            _ => {}
        }
    }

    // ---- Where the notch is ----

    fn screen(&self) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.id == self.monitor)
    }

    /// Middle of the screen, its top, and physical pixels per page pixel.
    fn origin(&self) -> Option<(f64, f64, f64)> {
        let m = self.screen()?;
        let middle = f64::from(m.rect.left + m.rect.right) / 2.0;
        Some((middle, f64::from(m.rect.top), m.scale_factor.max(0.5)))
    }

    /// Left, top, right and bottom of the window.
    fn home(&self) -> Option<[f64; 4]> {
        let (middle, top, scale) = self.origin()?;
        let left = (middle - WINDOW.0 * scale / 2.0).round();
        let right = left + (WINDOW.0 * scale).round();
        Some([left, top, right, top + (WINDOW.1 * scale).round()])
    }

    fn place(&self) -> Vec<Do> {
        let Some([left, top, right, bottom]) = self.home() else {
            return vec![];
        };
        let rect = json!({ "left": left, "top": top, "right": right, "bottom": bottom });
        vec![call("set_self_position", json!({ "rect": rect }))]
    }

    fn reserve(&self) -> Do {
        let wanted = self.config.as_ref().is_some_and(|c| c.hide == "never");
        match (self.screen(), self.origin()) {
            (Some(m), Some((_, _, scale))) if wanted => {
                let bottom = m.rect.top + (ROOM * scale).round() as i32;
                let rect = json!({
                    "left": m.rect.left,
                    "top": m.rect.top,
                    "right": m.rect.right,
                    "bottom": bottom,
                });
                call("register_app_bar", json!({ "rect": rect, "edge": "Top" }))
            }
            _ => call("unregister_app_bar", json!({})),
        }
    }

    /// Shows the notch once its place and settings are known.
    fn begin(&mut self) -> Vec<Do> {
        if self.ready || self.config.is_none() || self.screen().is_none() {
            return vec![];
        }
        self.ready = true;
        let mut todo = vec![Do::Ghost(true)];
        todo.extend(self.place());
        todo.push(self.reserve());
        todo.push(call(
            "set_current_widget_status",
            json!({ "status": "Ready" }),
        ));
        // What was missed while the PC was off.
        todo.extend(self.tick());
        todo
    }

    // ---- Opening and closing ----

    fn face(&self) -> Face {
        if self.alert().is_some() {
            return Face::Alert;
        }
        if self.now < self.level {
            return Face::Level;
        }
        if self.now < self.song && self.playing().is_some() {
            return Face::Song;
        }
        let hide = self.config.as_ref().map_or("never", |c| c.hide.as_str());
        let aside = hide == "always" || (hide == "covered" && self.covered);
        let end = self.timer.end;
        let ringing = self.timer.running() && self.now >= end && self.now < end + MINUTE;
        if !aside || self.near || ringing {
            Face::Clock
        } else if hide == "covered" && self.playing().is_some() {
            Face::Mini
        } else if self.muted() {
            Face::Badge
        } else {
            Face::Tucked
        }
    }

    fn size(&self, face: Face) -> (f64, f64) {
        let load = self.config.as_ref().is_some_and(|c| c.beside == "load");
        let clock = if load { WIDE } else { PILL.0 };
        let mic = if self.muted() { MIC } else { 0.0 };
        match face {
            Face::Alert => (ALERT.0, ALERT.1 + self.offered()),
            Face::Level => PILL,
            Face::Song => SONG,
            Face::Clock => (clock, PILL.1),
            Face::Mini => (MINI.0 + mic, MINI.1),
            Face::Badge => BADGE,
            Face::Tucked => (clock, 0.0),
        }
    }

    /// Under the pointer a new notification grows for what can be done with it.
    fn offered(&self) -> f64 {
        let used = self.solid || self.typing;
        let Some(d) = self.details.get(&self.alert).filter(|_| used) else {
            return 0.0;
        };
        if !self.show_text {
            return if d.input.is_some() { BUTTONS } else { 0.0 };
        }
        let reply = if d.input.is_some() { REPLY } else { 0.0 };
        let more = d.buttons.iter().any(|b| !b.sends);
        reply + if more { BUTTONS } else { 0.0 }
    }

    /// The dock's delays, for coming and for going.
    fn wait(&self, name: &'static str, show: bool) -> Do {
        let ms = if show {
            self.dock.delay_to_show
        } else {
            self.dock.delay_to_hide
        };
        Do::After { name, ms }
    }

    fn mouse(&mut self, x: f64, y: f64) -> Vec<Do> {
        self.pointer = (x, y);
        let Some((middle, top, scale)) = self.origin() else {
            return vec![];
        };
        let within = |(width, height): (f64, f64)| {
            (x - middle).abs() <= width * scale / 2.0 && y >= top && y - top <= height * scale
        };
        let face = self.face();
        let wide = self.size(Face::Clock).0;
        let mut todo = Vec::new();

        // Over a window only the very top calls it.
        let edge = match face {
            Face::Mini | Face::Badge | Face::Tucked => EDGE,
            _ => PILL.1 + EDGE,
        };
        let at_edge = !self.open && within((CARD, edge));
        if at_edge != self.at_edge {
            self.at_edge = at_edge;
            todo.push(self.wait("edge", at_edge));
        }

        let inside = within(match (self.open, face) {
            (true, _) => (CARD, GAP + self.height),
            (_, Face::Badge | Face::Tucked) => (wide, EDGE),
            _ => self.size(face),
        });
        if self.by_key {
            if !inside {
                return todo;
            }
            self.by_key = false;
        }
        let passing = matches!(face, Face::Level | Face::Song | Face::Mini);
        let above = (passing || face == Face::Alert) && inside && within((wide, EDGE));
        if (inside, above) != (self.inside, self.above) {
            (self.inside, self.above) = (inside, above);
            todo.push(if passing && inside && !above {
                let ms = REST;
                Do::After { name: "hover", ms }
            } else {
                self.wait("hover", inside)
            });
        }
        todo
    }

    /// The pointer asks for the card. On a notification it only does so at the very top,
    /// anywhere else the card would take the place of what is about to be clicked.
    fn called(&self) -> bool {
        let free = self.above || self.alert().is_none();
        self.inside && free && !self.typing && !self.open && !self.hidden
    }

    fn set_open(&mut self, open: bool) -> Vec<Do> {
        if self.open == open {
            return vec![];
        }
        if open && self.alert().is_some() {
            self.tab = Tab::Notifications;
        }
        self.alert = 0;
        self.song = 0.0;
        self.typing = false;
        self.seeking = None;
        self.replying = 0;
        self.open = open;
        self.by_key = false;
        self.inside = open;
        self.near = false;
        self.at_edge = false;
        self.dragging = false;
        let mut todo = self.tune();
        if open {
            // It may have been moved in Sonar itself since.
            todo.push(sonar(json!({})));
        }
        todo
    }

    /// Listens to what is needed now and drops the rest.
    fn tune(&mut self) -> Vec<Do> {
        let mut wanted = ALWAYS.to_vec();
        if self.open {
            wanted.extend(self.tab.needs());
        }
        // Seelen keeps every copy, passwords included. Unless asked to, the notch erases them.
        if !self.keep_copies && !wanted.contains(&COPIES) {
            wanted.push(COPIES);
        }
        let mut todo = Vec::new();
        for (event, _) in self.listening.iter().filter(|s| !wanted.contains(s)) {
            todo.push(Do::Unlisten(event));
            if *event == COPIES.0 {
                // Once the card is out of sight.
                let ms = SECOND;
                todo.push(Do::After { name: "flush", ms });
            }
        }
        for (event, cmd) in wanted.iter().filter(|s| !self.listening.contains(s)) {
            todo.push(Do::Listen(event));
            todo.push(ask(cmd, json!({}), event));
        }
        self.listening = wanted;
        if self.open && self.tab == Tab::Music {
            // Its time bar moves every second.
            todo.extend(self.tick());
        }
        if self.open && self.tab == Tab::Controls {
            // Night light has no event.
            todo.push(help("night", json!({}), "night-light"));
        }
        if self.open && self.tab == Tab::Notifications {
            // Going past them with the wheel is not looking at them.
            todo.push(Do::After {
                name: "seen",
                ms: LOOK,
            });
        }
        todo
    }

    fn go(&mut self, tab: Tab) -> Vec<Do> {
        if tab == self.tab {
            return vec![];
        }
        self.back = (tab as usize) < self.tab as usize;
        self.tab = tab;
        self.tune()
    }

    fn mark_seen(&mut self) -> Option<Do> {
        let unseen = self.unseen();
        self.seen = self.now;
        unseen.then(|| Do::Save {
            key: "seen",
            value: self.now.to_string(),
        })
    }

    fn unseen(&self) -> bool {
        self.notes.iter().any(|n| n.date as f64 > self.seen)
    }

    // ---- Time ----

    fn timer(&mut self, name: &str) -> Vec<Do> {
        match name {
            "edge" => {
                self.near = self.at_edge;
                vec![]
            }
            // Not while a window is dragged to the top: Windows shows its own menu there.
            "hover" if self.called() => {
                let button = json!({ "key": "0x01" });
                vec![ask("get_key_state", button, "mouse-button")]
            }
            "hover" if !self.inside && !self.dragging && !self.typing => self.set_open(false),
            "alert" if (self.solid || self.typing) && !self.open => {
                let ms = 0.5 * SECOND;
                vec![Do::After { name: "alert", ms }]
            }
            "alert" => {
                self.alert = 0;
                vec![]
            }
            // First it slides out of sight, then the window may go too.
            "level" if self.hidden && self.now < self.level + AWAY => {
                vec![Do::After {
                    name: "level",
                    ms: AWAY + 20.0,
                }]
            }
            "seen" if self.open && self.tab == Tab::Notifications => {
                self.mark_seen().into_iter().collect()
            }
            "called" if self.by_key && !self.typing => self.set_open(false),
            "tick" => self.tick(),
            // The page let the pictures go when it stopped listening.
            "flush" if !self.listening.contains(&COPIES) => {
                let copies = self.copies.history.iter_mut();
                for picture in copies.filter_map(|c| c.content.bitmap.as_mut()) {
                    *picture = String::new();
                }
                vec![]
            }
            "breath" => self.follow_beat().into_iter().collect(),
            _ => vec![],
        }
    }

    fn local(&self, at: f64) -> f64 {
        at + self.zone * MINUTE
    }

    fn today(&self) -> i64 {
        (self.local(self.now) / MINUTE) as i64 / calendar::DAY
    }

    fn show_day(&mut self, day: i64) -> Vec<Do> {
        self.day = day;
        self.month = calendar::month_of(day);
        self.go(Tab::Calendar)
    }

    fn write_down(&mut self, day: &str, text: &str) -> Vec<Do> {
        let (Ok(day), false) = (day.parse(), text.trim().is_empty()) else {
            return vec![];
        };
        let (minute, text) = calendar::read(text, self.half_day);
        let text = if text.is_empty() {
            "Reminder".into()
        } else {
            text.chars().take(200).collect()
        };
        // Windows counts its notifications from 1, these stay out of their way.
        let id = (self.now / 100.0) as u64 as u32 | 1 << 31;
        let mut new = Reminder {
            id,
            day,
            minute,
            text,
            rang: 0.0,
        };
        // For a time that is over it is too late to ring.
        if new.at(self.zone).is_some_and(|at| at <= self.now) {
            new.rang = 1.0;
        }
        self.reminders.push(new);
        vec![self.save_reminders()]
    }

    fn save_reminders(&self) -> Do {
        let value = json!(self.reminders).to_string();
        let key = "reminders";
        Do::Save { key, value }
    }

    /// Lets out what is due, as a notification of its own.
    fn remind(&mut self) -> Vec<Do> {
        if !self.ready {
            return vec![];
        }
        let (now, zone) = (self.now, self.zone);
        let (mut new, mut first) = (Vec::new(), false);
        for r in &mut self.reminders {
            // The notch of another monitor can be quicker. Then it still comes out here as well.
            let fresh = r.rang == 0.0 || now - r.rang < MINUTE;
            let due = fresh && r.at(zone).is_some_and(|at| at <= now);
            if due && !self.done.contains(&r.id) && self.rung.insert(r.id) {
                if r.rang == 0.0 {
                    (r.rang, first) = (now, true);
                }
                new.push(Note::reminder(r.id, now as i64, &r.text));
            }
        }
        let Some(id) = new.last().map(|n| n.id) else {
            return vec![];
        };
        self.notes.splice(0..0, new);
        let mut todo = Vec::new();
        if first {
            todo.push(self.save_reminders());
        }
        if self.screen().is_some_and(|m| m.is_primary) {
            todo.push(Do::Beep);
        }
        if !self.open && !self.solid && !self.typing {
            self.alert = id;
            let ms = MINUTE;
            todo.push(Do::After { name: "alert", ms });
        }
        todo
    }

    /// Rings a finished countdown and wakes up again when the clock next changes.
    fn tick(&mut self) -> Vec<Do> {
        let mut todo = self.remind();
        let done = self.timer.running() && self.now >= self.timer.end;
        if done && self.rang != self.timer.end {
            self.rang = self.timer.end;
            // One screen is enough, and an old one is not worth a sound.
            let main = self.screen().is_some_and(|m| m.is_primary);
            if main && self.now - self.timer.end < 5.0 * SECOND {
                todo.push(Do::Beep);
            }
        }
        let mut ms = MINUTE - self.now % MINUTE;
        if self.timer.running() && !done {
            let left = self.timer.end - self.now;
            ms = ms.min(left - ((left / SECOND).ceil() - 1.0) * SECOND);
        }
        if self.open
            && self.tab == Tab::Music
            && let Some(p) = self.playing()
            && p.length().is_some()
        {
            ms = ms.min(SECOND - p.position(self.now) % SECOND);
        }
        // A little late rather than a little early, which would show the same time twice.
        let ms = ms.max(0.0) + 5.0;
        todo.push(Do::After { name: "tick", ms });
        todo
    }

    fn set_timer(&mut self, timer: Countdown) -> Vec<Do> {
        self.timer = timer;
        let value = json!(timer).to_string();
        let mut todo = vec![Do::Save {
            key: "timer",
            value,
        }];
        todo.extend(self.tick());
        todo
    }

    // ---- What Seelen says ----

    fn data(&mut self, event: &str, json: &str) -> serde_json::Result<Vec<Do>> {
        let mut todo = Vec::new();
        match event {
            "settings-changed" => {
                let settings: Settings = serde_json::from_str(json)?;
                self.half_day = settings.date_format.to_lowercase().contains('a');
                if self.active_packs != settings.active_icon_packs {
                    self.active_packs = settings.active_icon_packs;
                    self.icons = Icons::new(&self.packs, &self.active_packs);
                }
                self.pace = settings.polling_interval.max(1.0);
                self.dock = settings.by_widget.dock;
                let config = settings.by_widget.notch;
                let before = self.config.replace(config.clone());
                let same = before.as_ref().is_some_and(|c| c.replace == config.replace);
                if self.helper && !same {
                    todo.extend(self.pop_ups());
                }
                if self.ready && before.is_some_and(|c| c.hide != config.hide) {
                    todo.push(self.reserve());
                }
                todo.extend(self.begin());
            }
            "system::monitors-changed" => {
                let before = self.screen().map(|m| (m.rect, m.scale_factor));
                self.monitors = serde_json::from_str(json)?;
                let after = self.screen().map(|m| (m.rect, m.scale_factor));
                if self.ready && before != after {
                    todo.extend(self.place());
                    todo.push(self.reserve());
                }
                todo.extend(self.begin());
            }
            "global-mouse-move" => {
                let (x, y) = serde_json::from_str(json)?;
                todo = self.mouse(x, y);
            }
            "mouse-button" => {
                let held: bool = serde_json::from_str(json)?;
                if held && self.inside {
                    let ms = 200.0;
                    todo.push(Do::After { name: "hover", ms });
                } else if self.called() {
                    todo = self.set_open(true);
                }
            }
            "user::windows-changed" => {
                let windows: Vec<Window> = serde_json::from_str(json)?;
                self.covered = self.is_covered(&windows);
                let here = windows
                    .iter()
                    .filter(|w| w.monitor == self.monitor && !w.is_iconic);
                let front = here.max_by_key(|w| w.last_foreground_at);
                let hidden = front.is_some_and(|w| w.is_fullscreen);
                if hidden != self.hidden {
                    self.hidden = hidden;
                    if hidden {
                        todo.extend(self.set_open(false));
                    }
                }
            }
            "media-sessions" => {
                let before = self.player().filter(|p| p.playing).cloned();
                self.players = serde_json::from_str(json)?;
                let on = self.player().is_some_and(|p| p.playing);
                if let Some(p) = before.filter(|_| !on) {
                    self.last = Some((p, self.now + BREATH));
                    let ms = BREATH + 20.0;
                    todo.push(Do::After { name: "breath", ms });
                }
                todo.extend(self.new_song());
                todo.extend(self.follow_beat());
                if self.open && self.tab == Tab::Music {
                    todo.extend(self.tick());
                }
            }
            "media::devices" => {
                let before = self.output().map(|d| (d.id.clone(), d.volume, d.muted));
                (self.inputs, self.outputs) = serde_json::from_str(json)?;
                todo.extend(self.louder(before));
                todo.extend(self.follow_beat());
                if self.tab == Tab::Mixer {
                    let paths = mixer(&self.outputs).into_iter().filter_map(|r| r.path);
                    todo.extend(self.fetch_icons("path", paths.collect()));
                }
            }
            "helper" => {
                let news: News = serde_json::from_str(json)?;
                if news.up != self.helper {
                    // A new one knows nothing yet.
                    self.helper = news.up;
                    self.beat.clear();
                    todo.extend(self.follow_beat());
                    todo.extend(self.pop_ups().filter(|_| news.up));
                    todo.extend(news.up.then(|| self.claim_keys()));
                }
                self.sonar = news.volume;
                if news.key {
                    todo.extend(self.show_level());
                }
            }
            "message" => {
                if let Some(d) = serde_json::from_str::<Option<Details>>(json)? {
                    self.details.insert(d.id, d);
                }
            }
            "shortcuts" => {
                #[derive(Deserialize)]
                struct Answer {
                    taken: HashSet<String>,
                }
                self.taken = serde_json::from_str::<Answer>(json)?.taken;
            }
            "replied" => todo = self.act("dismiss", &self.sending.to_string(), 0.0),
            "global-focus-changed" => {
                let focus: Focus = serde_json::from_str(json)?;
                self.front = focus.umid.unwrap_or_default();
                // Opening the app is as good as reading them.
                self.notes.retain(|n| !(n.kept && n.app_umid == self.front));
            }
            "notifications" => {
                let before = std::mem::replace(&mut self.notes, serde_json::from_str(json)?);
                todo.extend(self.announce(&before));
                // Before their app takes them back.
                for n in &self.notes {
                    let new = before.iter().all(|b| b.id != n.id);
                    if new && n.content.launch.is_none() && !self.details.contains_key(&n.id) {
                        let lines: Vec<_> = n.lines().collect();
                        let body = json!({ "id": n.id, "app": n.app_umid, "lines": lines });
                        todo.push(help("message", body, "message"));
                    }
                }
                self.keep_taken_back(before);
                let there: HashSet<_> = self.notes.iter().map(|n| n.id).collect();
                self.details.retain(|id, _| there.contains(id));
                self.notes.sort_by_key(|n| -n.date);
                if self.open && self.tab == Tab::Notifications {
                    todo.extend(self.mark_seen());
                }
                let apps = self.notes.iter().filter(|n| !n.is_reminder());
                let apps = apps.map(|n| n.app_umid.clone()).collect();
                todo.extend(self.fetch_icons("umid", apps));
            }
            "notifications::mode-changed" => {
                let mode: String = serde_json::from_str(json)?;
                self.quiet = mode != "All";
            }
            "icon-packs" => {
                self.packs = serde_json::from_str(json)?;
                self.icons = Icons::new(&self.packs, &self.active_packs);
            }
            "system::cores-changed" => {
                let cores: Vec<Core> = serde_json::from_str(json)?;
                // The first time Seelen has nothing to compare with, and calls every core busy.
                if self.cpu.past.is_empty() && cores.iter().all(|c| c.usage >= 100.0) {
                    return Ok(todo);
                }
                let load = cores.iter().map(|c| c.usage).sum::<f64>() / cores.len().max(1) as f64;
                let name = cores.first().map(|c| short_name(&c.brand));
                let name = name.unwrap_or_default();
                self.cpu.add(load, format!("{load:.0}%"), name);
            }
            "system::gpus-changed" => {
                let gpus: Vec<Gpu> = serde_json::from_str(json)?;
                // The graphics card, not the small one inside the processor.
                let own = |g: &Gpu| g.dedicated_memory_total;
                if let Some(g) = gpus.iter().max_by(|a, b| own(a).total_cmp(&own(b))) {
                    let say = format!("{:.0}%", g.usage);
                    self.gpu.add(g.usage, say, short_name(&g.name));
                    self.gpu.extra = share(g.dedicated_memory_used, own(g));
                }
            }
            "system::memory-changed" => {
                let m: Memory = serde_json::from_str(json)?;
                let used = m.total - m.free;
                let load = used / m.total.max(1.0) * 100.0;
                self.memory
                    .add(load, format!("{load:.0}%"), share(used, m.total));
            }
            "system::network-changed" => {
                let all: Vec<Adapter> = serde_json::from_str(json)?;
                // Drivers and VPNs report the same traffic again, adding up would count it twice.
                let down = all.iter().map(|a| a.received).fold(0.0, f64::max);
                let up = all.iter().map(|a| a.transmitted).fold(0.0, f64::max);
                let detail = format!("{} up", speed(up));
                self.network.add(down, speed(down), detail);
            }
            "radio::changed" => self.radios = serde_json::from_str(json)?,
            "dark-mode-changed" => self.dark = serde_json::from_str(json)?,
            "night-light" => self.night = serde_json::from_str(json)?,
            "system-tray::changed" => self.tray = serde_json::from_str(json)?,
            "clipboard::data-changed" => {
                let mut copies: Clipboard = serde_json::from_str(json)?;
                if self.keep_copies {
                    copies.history.sort_by_key(|c| -c.timestamp);
                    self.copies = copies;
                } else {
                    todo = forget(&copies);
                }
            }
            _ => {}
        }
        Ok(todo)
    }

    fn is_covered(&self, windows: &[Window]) -> bool {
        let Some((middle, top, scale)) = self.origin() else {
            return false;
        };
        let (half, bottom) = (PILL.0 * scale / 2.0, top + PILL.1 * scale);
        let shown = windows.iter().filter(|w| !w.is_iconic);
        shown.filter_map(|w| w.rect).any(|r| {
            f64::from(r.left) < middle + half
                && f64::from(r.right) > middle - half
                && f64::from(r.top) < bottom
                && f64::from(r.bottom) > top
        })
    }

    /// Tells the helper whether Windows' own pop-ups should be off.
    fn pop_ups(&self) -> Option<Do> {
        let on = self.config.as_ref()?.replace;
        Some(help("replace", json!({ "on": on }), ""))
    }

    fn alert(&self) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == self.alert)
    }

    /// Lets a new notification out of the closed notch for a moment.
    fn announce(&mut self, before: &[Note]) -> Option<Do> {
        let new = |n: &&Note| {
            let recent = self.now - (n.date as f64) < PEEK;
            recent && !self.done.contains(&n.id) && before.iter().all(|b| b.id != n.id)
        };
        let id = self.notes.iter().filter(new).max_by_key(|n| n.date)?.id;
        // One that is about to be clicked or answered must not turn into another.
        if self.quiet || self.open || self.hidden || self.solid || self.typing {
            return None;
        }
        self.alert = id;
        let ms = PEEK;
        Some(Do::After { name: "alert", ms })
    }

    /// Discord takes every notification back after a few seconds, read or not. Those stay here
    /// until the user dismisses them or opens the app.
    fn keep_taken_back(&mut self, before: Vec<Note>) {
        for mut note in before {
            let gone = self.notes.iter().all(|n| n.id != note.id);
            let quick = self.now - (note.date as f64) < TAKEN_BACK;
            let read = note.app_umid == self.front || self.done.contains(&note.id);
            if gone && !read && (note.kept || quick) {
                note.kept = true;
                self.notes.push(note);
            }
        }
    }

    fn finish(&mut self, ids: &[u32]) -> Do {
        let value = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        self.load("done", &value);
        Do::Save { key: "done", value }
    }

    /// Asks Seelen once for each icon it has not made yet. They arrive with `icon-packs`.
    fn fetch_icons(&mut self, kind: &'static str, apps: Vec<String>) -> Vec<Do> {
        let missing = apps
            .into_iter()
            .filter(|app| !app.is_empty() && self.icons.find(app).is_none());
        let new: Vec<_> = missing.filter(|a| self.asked.insert(a.clone())).collect();
        new.into_iter()
            .map(|app| call("get_icon", json!({ kind: app })))
            .collect()
    }

    // ---- Music and volume ----

    fn player(&self) -> Option<&Player> {
        let all = &self.players;
        all.iter()
            .find(|p| p.umid == self.source)
            .or_else(|| all.iter().find(|p| p.playing && p.default))
            .or_else(|| all.iter().find(|p| p.playing))
            .or_else(|| all.iter().find(|p| p.default))
            .or_else(|| all.first())
    }

    fn playing(&self) -> Option<&Player> {
        let last = self.last.as_ref().filter(|(_, until)| self.now < *until);
        let on = self.player().filter(|p| p.playing);
        on.or(last.map(|(p, _)| p))
    }

    /// Announces what starts to play.
    fn new_song(&mut self) -> Option<Do> {
        let p = self.player().filter(|p| p.playing && !p.title.is_empty())?;
        let song = (p.umid.clone(), p.title.clone());
        let before = std::mem::replace(&mut self.heard, song);
        let same = before == self.heard || before.1.is_empty();
        if same || self.open || self.quiet || self.hidden {
            return None;
        }
        self.song = self.now + PEEK;
        let ms = PEEK + 20.0;
        Some(Do::After { name: "song", ms })
    }

    /// Tells the helper whose loudness the bars should follow.
    fn follow_beat(&mut self) -> Option<Do> {
        let mut rows = mixer(&self.outputs);
        rows.retain(|r| self.helper && self.playing().is_some_and(|p| r.plays(p)));
        let session = rows.pop().map(|r| r.session).unwrap_or_default();
        if session == self.beat {
            return None;
        }
        self.beat = session;
        Some(help("beat", json!({ "session": self.beat }), ""))
    }

    fn seek(&mut self, to: f64) -> Vec<Do> {
        let now = self.now;
        let Some(id) = self.player().map(|p| p.umid.clone()) else {
            return vec![];
        };
        for p in self.players.iter_mut().filter(|p| p.umid == id) {
            p.jump(to * SECOND, now);
        }
        let position = (to * 1e9) as i64;
        let mut todo = vec![call(
            "media_seek",
            json!({ "id": id, "position": position }),
        )];
        todo.extend(self.tick());
        todo
    }

    fn output(&self) -> Option<&Device> {
        self.outputs.iter().find(|d| d.is_default_multimedia)
    }

    fn microphone(&self) -> Option<&Device> {
        self.inputs.iter().find(|d| d.is_default_multimedia)
    }

    fn muted(&self) -> bool {
        self.on("microphone")
    }

    /// Volume in percent and mute of what is heard.
    fn pc(&self) -> Option<(f64, bool)> {
        let windows = || self.output().map(|d| (d.volume * 100.0, d.muted));
        self.sonar.map(|s| (s.level, s.muted)).or_else(windows)
    }

    /// Shows a volume that was changed with the headset or in another program.
    fn louder(&mut self, before: Option<(String, f64, bool)>) -> Option<Do> {
        let ((id, volume, muted), now) = (before?, self.output()?);
        if id != now.id {
            // Another device is not another volume, but Sonar may be in charge now, or no more.
            return Some(sonar(json!({})));
        }
        let same = (volume * 100.0).round() == (now.volume * 100.0).round() && muted == now.muted;
        if same || self.sonar.is_some() || self.now < self.own {
            return None;
        }
        self.show_level()
    }

    fn show_level(&mut self) -> Option<Do> {
        if self.open {
            return None;
        }
        self.level = self.now + LEVEL;
        let ms = LEVEL + 20.0;
        Some(Do::After { name: "level", ms })
    }

    /// Tells the other monitors that this one changed the volume.
    fn claim(&mut self) -> Option<Do> {
        let known = self.own - self.now > 0.5 * SECOND;
        self.own = self.now + SECOND;
        let value = self.now.to_string();
        (!known).then_some(Do::Save { key: "own", value })
    }

    /// What a volume control moves: `pc`, `player`, or one app of the mixer.
    fn volumes(&self, key: &str) -> Vec<AppVolume> {
        let rows = mixer(&self.outputs);
        match (key, self.player()) {
            ("pc", _) => vec![],
            ("player", Some(p)) => rows.into_iter().filter(|r| r.plays(p)).collect(),
            _ => rows.into_iter().filter(|r| r.key() == key).collect(),
        }
    }

    /// Level and mute of a volume control. Without its own volume a player uses the PC's.
    fn volume(&self, key: &str) -> Option<(f64, bool)> {
        let (level, _) = self.actual_volume(key)?;
        Some((self.held(key, level), self.on(&format!("mute {key}"))))
    }

    fn actual_volume(&self, key: &str) -> Option<(f64, bool)> {
        let rows = self.volumes(key);
        if rows.is_empty() {
            return self.pc();
        }
        let level = rows.iter().map(|r| r.level).fold(0.0, f64::max);
        Some((level * 100.0, rows.iter().all(|r| r.muted)))
    }

    fn held(&self, key: &str, actual: f64) -> f64 {
        match self.held.get(key) {
            Some((value, until)) if self.now < *until => *value,
            _ => actual,
        }
    }

    /// The same change for every place `key` stands for.
    fn on_volume(&self, key: &str, cmd: &'static str, extra: Value) -> Vec<Do> {
        let rows = self.volumes(key);
        let mut places: Vec<_> = rows
            .iter()
            .map(|r| (r.device.as_str(), Some(r.session.as_str())))
            .collect();
        if places.is_empty() {
            places.extend(self.output().map(|d| (d.id.as_str(), None)));
        }
        let args = places.into_iter().map(|(device, session)| {
            let mut args = extra.clone();
            args["deviceId"] = json!(device);
            args["sessionId"] = json!(session);
            args
        });
        args.map(|args| call(cmd, args)).collect()
    }

    // ---- Shortcuts ----

    /// The keys for it: the user's, or those Windows has.
    fn keys_of(&self, action: &str) -> Option<String> {
        let own = self.shortcuts.get(action).map(|s| s.say());
        own.or_else(|| {
            let (.., windows) = keys::ACTIONS.iter().find(|(a, ..)| *a == action)?;
            (!windows.is_empty()).then(|| (*windows).into())
        })
    }

    /// Gives an action the keys that were pressed, or none for the key 0.
    fn bind(&mut self, action: &str, key: f64, mods: &str) -> Vec<Do> {
        let known = keys::ACTIONS.iter().any(|(a, ..)| *a == action);
        let new = Shortcut::new(mods.parse().unwrap_or(0), key as u32);
        if !known || (new.is_none() && key != 0.0) {
            return vec![];
        }
        self.shortcuts.remove(action);
        if let Some(new) = new {
            // The same keys cannot do two things.
            self.shortcuts.retain(|_, s| *s != new);
            self.shortcuts.insert(action.into(), new);
        }
        let value = json!(self.shortcuts).to_string();
        let key = "shortcuts";
        vec![Do::Save { key, value }, self.claim_keys()]
    }

    fn claim_keys(&self) -> Do {
        let all = self.shortcuts.iter();
        let all = all.map(|(name, s)| json!({ "name": name, "mods": s.mods, "key": s.key }));
        let body = json!({ "all": all.collect::<Vec<_>>() });
        help("shortcuts", body, "shortcuts")
    }

    /// Does what a shortcut stands for, on the monitor with the pointer.
    fn fire(&mut self, action: &str) -> Vec<Do> {
        let (x, y) = self.pointer;
        let here = self.screen().is_some_and(|m| {
            let r = m.rect;
            (f64::from(r.left)..f64::from(r.right)).contains(&x)
                && (f64::from(r.top)..f64::from(r.bottom)).contains(&y)
        });
        if !here {
            return vec![];
        }
        let named = |(_, name): &&(Tab, &str)| action.strip_prefix("tab ") == Some(*name);
        let page = match TABS.iter().find(named) {
            Some((tab, _)) => *tab,
            None if action == "calendar" => Tab::Calendar,
            None => return self.act(action, "", 0.0),
        };
        if self.hidden {
            return vec![];
        }
        if self.open && self.tab == page {
            return self.set_open(false);
        }
        let opens = !self.open;
        let mut todo = self.set_open(true);
        todo.extend(match page {
            Tab::Calendar => self.show_day(self.today()),
            _ => self.go(page),
        });
        if opens {
            self.by_key = true;
            let ms = CALLED;
            todo.push(Do::After { name: "called", ms });
        }
        todo
    }

    // ---- Switches ----

    /// What Windows last said about it.
    fn actual(&self, switch: &str) -> Option<bool> {
        match switch.split_once(' ').unwrap_or((switch, "")) {
            ("dark", _) => Some(self.dark),
            ("night", _) => Some(self.night),
            ("quiet", _) => Some(self.quiet),
            ("radio", kind) => {
                let radio = self.radios.iter().find(|r| r.kind == kind);
                radio.map(|r| r.is_enabled)
            }
            ("microphone", _) => self.microphone().map(|d| d.muted),
            ("mute", key) => self.actual_volume(key).map(|(_, muted)| muted),
            _ => None,
        }
    }

    /// What it shows.
    fn on(&self, switch: &str) -> bool {
        let wanted = self.switches.get(switch).map(|s| s.wanted);
        wanted.or_else(|| self.actual(switch)).unwrap_or(false)
    }

    fn flip(&mut self, switch: &str) -> Vec<Do> {
        if self.actual(switch).is_none() {
            return vec![];
        }
        let wanted = !self.on(switch);
        if let Some(s) = self.switches.get_mut(switch) {
            s.wanted = wanted;
            return vec![];
        }
        self.turn(switch, wanted)
    }

    fn turn(&mut self, switch: &str, on: bool) -> Vec<Do> {
        let mut todo = match switch.split_once(' ').unwrap_or((switch, "")) {
            ("dark", _) => vec![call("set_system_dark_mode", json!({ "enabled": on }))],
            ("night", _) => vec![help("night", json!({ "on": on }), "night-light")],
            ("quiet", _) => {
                let mode = if on { "PriorityOnly" } else { "All" };
                vec![call("set_notifications_mode", json!({ "mode": mode }))]
            }
            ("radio", kind) => {
                let args = json!({ "kind": kind, "enabled": on });
                vec![call("set_radios_state", args)]
            }
            ("microphone", _) => {
                let id = self.microphone().map(|d| d.id.clone());
                let args = json!({ "deviceId": id, "sessionId": null });
                vec![call("media_toggle_mute", args)]
            }
            (_, key) if self.sonar.is_some() && self.volumes(key).is_empty() => {
                vec![sonar(json!({ "muted": on }))]
            }
            (_, key) => {
                let mut todo = self.on_volume(key, "media_toggle_mute", json!({}));
                todo.extend(self.claim());
                todo
            }
        };
        let (wanted, sent, at) = (on, on, self.now);
        self.switches
            .insert(switch.into(), Switch { wanted, sent, at });
        let ms = SETTLE + 20.0;
        todo.push(Do::After { name: "settle", ms });
        todo
    }

    /// Lets go of the switches that arrived, or sends what was pressed meanwhile.
    fn settle(&mut self) -> Vec<Do> {
        let done = |(name, s): (&String, &Switch)| {
            let there = self.actual(name) == Some(s.sent) || self.now - s.at >= SETTLE;
            there.then(|| name.clone())
        };
        let done: Vec<_> = self.switches.iter().filter_map(done).collect();
        let mut todo = Vec::new();
        for name in done {
            let last = self.switches.remove(&name);
            // One that never arrived is not tried again, it shows how things are.
            if let Some(s) = last.filter(|s| s.wanted != s.sent)
                && self.actual(&name) == Some(!s.wanted)
            {
                todo.extend(self.turn(&name, s.wanted));
            }
        }
        todo
    }

    // ---- What the user does ----

    fn act(&mut self, act: &str, arg: &str, value: f64) -> Vec<Do> {
        let player = |cmd| match self.player() {
            Some(p) => vec![call(cmd, json!({ "id": p.umid }))],
            None => vec![],
        };
        match act {
            "tab" => match TABS.iter().find(|(_, name)| *name == arg) {
                Some((tab, _)) => self.go(*tab),
                None => vec![],
            },
            "wheel" => {
                let (turned, at) = self.wheel;
                let turned = if self.now - at < 300.0 { turned } else { 0.0 } + value;
                self.wheel = (turned % CLICK, self.now);
                let last = TABS.len() - 1;
                let next = self.tab as usize as f64 + (turned / CLICK).trunc();
                self.go(TABS[next.clamp(0.0, last as f64) as usize].0)
            }
            "drag" => {
                self.dragging = value > 0.0;
                if self.dragging {
                    return vec![];
                }
                let to = self.seeking.take();
                let mut todo = to.map(|to| self.seek(to)).unwrap_or_default();
                if !self.inside {
                    todo.push(self.wait("hover", false));
                }
                todo
            }

            "play" => player("media_toggle_play_pause"),
            "previous" => player("media_prev"),
            "next" => player("media_next"),
            "source" => {
                let shown = self.player().map(|p| p.umid.clone());
                let at = self
                    .players
                    .iter()
                    .position(|p| Some(&p.umid) == shown.as_ref());
                let next = at.map_or(0, |i| i + 1) % self.players.len().max(1);
                self.source = self
                    .players
                    .get(next)
                    .map(|p| p.umid.clone())
                    .unwrap_or_default();
                vec![]
            }

            // While the bar is held only its time changes, the music jumps when it is let go.
            "seek" if self.dragging => {
                self.seeking = Some(value);
                vec![]
            }
            "seek" => self.seek(value),
            "volume" => {
                let value = value.clamp(0.0, 100.0);
                self.held.insert(arg.into(), (value, self.now + 800.0));
                if self.sonar.is_some() && self.volumes(arg).is_empty() {
                    return vec![sonar(json!({ "level": value }))];
                }
                let level = json!({ "level": value / 100.0 });
                let mut todo = self.on_volume(arg, "set_volume_level", level);
                todo.extend(self.claim());
                todo
            }
            "mute" | "radio" => self.flip(&format!("{act} {arg}")),
            "microphone" | "night" | "dark" | "quiet" => self.flip(act),
            "output" => ["multimedia", "console"]
                .map(|role| {
                    call(
                        "media_set_default_device",
                        json!({ "id": arg, "role": role }),
                    )
                })
                .into(),
            "brightness" => {
                let value = value.clamp(0.0, 100.0).round();
                self.held
                    .insert("brightness".into(), (value, self.now + 1500.0));
                let args = json!({ "id": self.monitor, "brightness": value as u8 });
                vec![call("set_monitor_brightness", args)]
            }
            "lock" => vec![call("lock", json!({}))],
            "popup" => self.popup(arg),

            "note" => {
                let note = self.notes.iter().find(|n| n.id.to_string() == arg);
                let Some(n) = note.cloned() else {
                    return vec![];
                };
                let launch = self.details.get(&n.id).and_then(|d| d.launch.clone());
                let mut todo = self.act("dismiss", arg, 0.0);
                if n.is_reminder() {
                    let day = self.reminders.iter().find(|r| r.id == n.id).map(|r| r.day);
                    todo.extend(self.set_open(true));
                    todo.extend(self.show_day(day.unwrap_or(self.today())));
                    return todo;
                }
                todo.push(match launch {
                    Some(args) => press(&n.app_umid, &args, json!({}), "opened"),
                    None => {
                        let args = json!({
                            "id": n.id,
                            "umid": n.app_umid,
                            "args": n.content.launch.unwrap_or_default(),
                            "activationType": n.content.activation,
                            "inputData": {},
                        });
                        ask("activate_notification", args, "opened")
                    }
                });
                self.opened = n.app_umid;
                todo
            }
            "typing" => {
                self.typing = value > 0.0;
                if self.typing || self.inside {
                    return vec![];
                }
                vec![self.wait("hover", false)]
            }
            // Opens or closes a row of the list for a reply.
            "answer" => {
                let id = arg.parse().unwrap_or_default();
                self.replying = if self.replying == id { 0 } else { id };
                vec![]
            }
            // `arg` is a notification and one of its buttons.
            "press" => {
                let (id, button) = arg.split_once(' ').unwrap_or_default();
                let note = self.notes.iter().find(|n| n.id.to_string() == id);
                let Some(app) = note.map(|n| n.app_umid.clone()) else {
                    return vec![];
                };
                let details = id.parse().ok().and_then(|id| self.details.get(&id));
                let button = button
                    .parse()
                    .ok()
                    .and_then(|i: usize| details?.buttons.get(i));
                let Some(args) = button.map(|b| b.args.clone()) else {
                    return vec![];
                };
                let mut todo = self.act("dismiss", id, 0.0);
                todo.push(press(&app, &args, json!({}), ""));
                todo
            }
            "dismiss" => {
                let gone = |n: &&Note| n.id.to_string() == arg || n.app_umid == arg;
                let gone: Vec<_> = self.notes.iter().filter(gone).cloned().collect();
                let ids: Vec<_> = gone.iter().map(|n| n.id).collect();
                if ids.contains(&self.alert) {
                    self.alert = 0;
                }
                let mut todo = vec![self.finish(&ids)];
                // Windows no longer has the kept ones.
                let there = gone.iter().filter(|n| !n.kept);
                todo.extend(there.map(|n| call("notifications_close", json!({ "id": n.id }))));
                todo
            }
            "clear-notes" => {
                let ids: Vec<_> = self.notes.iter().map(|n| n.id).collect();
                vec![
                    self.finish(&ids),
                    call("notifications_close_all", json!({})),
                ]
            }
            "show-text" => {
                self.show_text = !self.show_text;
                vec![flag("showText", self.show_text)]
            }

            "copy" => {
                self.copied = (arg.into(), self.now + 1500.0);
                vec![call("clipboard_set_content", json!({ "id": arg }))]
            }
            "pin" => {
                let pinned = self.copies.pinned_ids.iter().any(|id| id == arg);
                let cmd = if pinned {
                    "clipboard_unpin_entry"
                } else {
                    "clipboard_pin_entry"
                };
                vec![call(cmd, json!({ "id": arg }))]
            }
            "forget" => vec![call("clipboard_delete_entry", json!({ "id": arg }))],
            "clear-copies" => vec![call("clipboard_clear_history", json!({}))],
            "kind" => {
                self.kind = view::KINDS
                    .iter()
                    .find(|(name, _)| *name == arg)
                    .and_then(|(_, kind)| *kind);
                vec![]
            }
            "keep-copies" => {
                self.keep_copies = !self.keep_copies;
                let mut todo = vec![flag("keepCopies", self.keep_copies)];
                if self.keep_copies {
                    // Ask again: what was listened to until now was only being erased.
                    self.listening.retain(|s| *s != COPIES);
                } else {
                    todo.extend(forget(&self.copies));
                    self.copies = Clipboard::default();
                }
                todo.extend(self.tune());
                todo
            }

            "tray" | "tray-menu" | "tray-open" => {
                let action = match act {
                    "tray" => "LeftClick",
                    "tray-menu" => "RightClick",
                    _ => "LeftDoubleClick",
                };
                let args = json!({ "id": arg, "action": action });
                vec![call("send_system_tray_icon_action", args)]
            }

            "screenshot" | "record" | "snipping-tool" => {
                // Like Win+Shift+S and Win+Shift+R. The documented links only open the tool's
                // window, unless a packaged app asks. `type=snapshot` would save the whole
                // desktop at once.
                let path = match act {
                    "screenshot" => "ms-screenclip:capture?clippingMode=Rectangle",
                    "record" => "ms-screenclip:capture?type=recording",
                    _ => "shell:AppsFolder\\Microsoft.ScreenSketch_8wekyb3d8bbwe!App",
                };
                let mut todo = self.set_open(false);
                todo.push(call("open_file", json!({ "path": path })));
                todo
            }

            "folder" => {
                let mut todo = self.set_open(false);
                todo.push(help("folder", json!({ "of": arg }), "folder"));
                todo
            }
            "start-timer" => {
                let total = arg.parse::<f64>().unwrap_or(5.0).clamp(1.0, 600.0) * MINUTE;
                self.set_timer(Countdown {
                    end: self.now + total,
                    left: 0.0,
                    total,
                })
            }
            "pause-timer" => {
                let left = self.timer.left(self.now);
                self.set_timer(Countdown {
                    end: self.now + left,
                    left: if self.timer.running() { left } else { 0.0 },
                    ..self.timer
                })
            }
            "stop-timer" => self.set_timer(Countdown::default()),

            "fire" => self.fire(arg),
            "calendar" => self.show_day(self.today()),
            "day" => self.show_day(arg.parse().unwrap_or(self.today())),
            "month" => {
                self.month += arg.parse::<i64>().unwrap_or_default();
                vec![]
            }
            "forget-reminder" => {
                self.reminders.retain(|r| r.id.to_string() != arg);
                vec![self.save_reminders()]
            }
            _ => vec![],
        }
    }

    /// Sends what was typed below a notification. It stays until the reply is on its way.
    fn reply(&mut self, id: &str, text: &str) -> Vec<Do> {
        let id = id.parse().unwrap_or_default();
        // Enter pressed twice is not two replies.
        if self.sending == id && self.failed != id {
            return vec![];
        }
        let note = self.notes.iter().find(|n| n.id == id);
        let (Some(note), Some(d)) = (note, self.details.get(&id)) else {
            return vec![];
        };
        let send = d.buttons.iter().find(|b| b.sends);
        let (Some(send), Some(field), false) = (send, &d.input, text.trim().is_empty()) else {
            return vec![];
        };
        let typed = json!({ &field.id: text });
        let todo = vec![press(&note.app_umid, &send.args, typed, "replied")];
        (self.sending, self.failed) = (id, 0);
        todo
    }

    /// Seelen's own windows for the things that need more room.
    fn popup(&mut self, name: &str) -> Vec<Do> {
        let (id, below) = match name {
            "wifi" => ("@seelen/network-popup", true),
            "bluetooth" => ("@seelen/bluetooth-popup", true),
            "power" => ("@seelen/power-menu", false),
            "settings" => ("@seelen/settings", false),
            _ => return vec![],
        };
        let mut payload = json!({ "id": id });
        if let Some((middle, top, scale)) = self.origin().filter(|_| below) {
            let y = top + (ROOM + 8.0) * scale;
            payload["desiredPosition"] = json!({ "x": middle.round(), "y": y.round() });
            payload["alignX"] = json!("Center");
            payload["alignY"] = json!("Start");
        }
        if name == "settings" {
            payload["customArgs"] = json!({ "route": "/widget?id=@winloaf/notch" });
        }
        let mut todo = self.set_open(false);
        todo.push(call("trigger_widget", json!({ "payload": payload })));
        todo
    }
}

impl AppVolume {
    fn key(&self) -> String {
        format!("{}|{}", self.device, self.app)
    }
}

/// Presses a notification or one of its buttons, the way Windows' own pop-up does.
fn press(app: &str, args: &str, inputs: Value, reply: &'static str) -> Do {
    let body = json!({ "app": app, "args": args, "inputs": inputs });
    help("press", body, reply)
}

/// "3.3 of 16.8 GB"
fn share(used: f64, total: f64) -> String {
    format!("{:.1} of {:.1} GB", used / 1e9, total / 1e9)
}

/// Bytes a second, the way internet speeds are written.
fn speed(bytes: f64) -> String {
    let bits = bytes * 8.0;
    match bits {
        ..1e6 => format!("{:.0} Kbps", bits / 1e3),
        ..1e7 => format!("{:.1} Mbps", bits / 1e6),
        _ => format!("{:.0} Mbps", bits / 1e6),
    }
}

fn flag(key: &'static str, on: bool) -> Do {
    let value = if on { "1" } else { "0" }.into();
    Do::Save { key, value }
}

fn forget(copies: &Clipboard) -> Vec<Do> {
    let each = copies.history.iter();
    each.map(|c| call("clipboard_delete_entry", json!({ "id": c.id })))
        .collect()
}

/// The only unsafe code: handing text to the page and back.
#[cfg(target_arch = "wasm32")]
mod page {
    use super::*;
    use std::cell::RefCell;

    thread_local!(static STATE: RefCell<(App, String)> = RefCell::default());

    #[link(wasm_import_module = "page")]
    unsafe extern "C" {
        fn run(text: *const u8, len: usize);
    }

    /// Room for a message. The page fills it and passes it to `receive`.
    #[unsafe(no_mangle)]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
    }

    /// # Safety
    /// `text` and `len` must be a buffer from `alloc` that was not received before.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn receive(text: *mut u8, len: usize) {
        let text = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(text, len)) };
        let todo = STATE.with_borrow_mut(|(app, painted)| {
            let Ok(message) = serde_json::from_slice::<Message>(&text) else {
                return vec![Do::Log("could not read a message from the page".into())];
            };
            let mut todo = app.handle(message);
            let html = app.view();
            if html != *painted {
                painted.clone_from(&html);
                todo.insert(0, Do::Paint(html));
            }
            todo
        });
        if !todo.is_empty() {
            let text = serde_json::to_string(&todo).unwrap_or_default();
            unsafe { run(text.as_ptr(), text.len()) };
        }
    }
}

#[cfg(test)]
mod tests;
