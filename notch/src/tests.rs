use super::*;

/// 2026-12-31 15:53:00 UTC, and a zone five hours behind.
const NOW: f64 = 1_798_732_380_000.0;
const ZONE: f64 = -300.0;

struct Notch {
    app: App,
    now: f64,
}

impl Notch {
    /// Started and placed on a 1920x1080 screen, with the pointer elsewhere.
    fn new() -> Self {
        let mut notch = Self::with(json!({}));
        notch.data("system::monitors-changed", screens(1.0));
        notch.data("settings-changed", json!({ "dateFormat": "hh:mm A" }));
        notch
    }

    fn with(saved: Value) -> Self {
        let mut notch = Self {
            app: App::default(),
            now: NOW,
        };
        notch.send(json!({ "start": { "monitor": "one", "saved": saved } }));
        notch
    }

    /// Text typed below a notification.
    fn reply(&mut self, id: &str, text: &str) -> Vec<Do> {
        self.send(json!({ "ui": { "act": "reply", "arg": id, "text": text } }))
    }

    /// Goes through text like the real page.
    fn send(&mut self, msg: Value) -> Vec<Do> {
        let text = json!({ "now": self.now, "zone": ZONE, "msg": msg }).to_string();
        self.app.handle(serde_json::from_str(&text).unwrap())
    }

    fn data(&mut self, event: &str, payload: Value) -> Vec<Do> {
        self.send(json!({ "data": { "type": "event", "event": event, "payload": payload } }))
    }

    fn act(&mut self, act: &str, arg: &str, value: f64) -> Vec<Do> {
        self.send(json!({ "ui": { "act": act, "arg": arg, "value": value } }))
    }

    fn open(&mut self, tab: &str) -> Vec<Do> {
        self.data("global-mouse-move", json!([960, 5]));
        self.hover(false);
        self.act("tab", tab, 0.0)
    }

    /// The pointer rested on the notch, with or without a mouse button down.
    fn hover(&mut self, held: bool) -> Vec<Do> {
        let todo = self.send(json!({ "timer": "hover" }));
        if calls(&todo, "get_key_state").is_empty() {
            return todo;
        }
        self.data("mouse-button", json!(held))
    }

    /// What the notch looks like: "open", "alert", "tucked" and so on, or "" for the clock.
    fn state(&self) -> String {
        let html = self.app.view();
        html.split('"').nth(3).unwrap().into()
    }

    /// The closed part, without the card behind it.
    fn pill(&self) -> String {
        let html = self.app.view();
        html.split(r#"<div class="card">"#).next().unwrap().into()
    }
}

fn screens(scale: f64) -> Value {
    json!([
        {
            "id": "one", "isPrimary": true, "scaleFactor": scale, "brightness": 70,
            "rect": { "left": 0, "top": 0, "right": 1920, "bottom": 1080 },
        },
        {
            "id": "two", "isPrimary": false, "scaleFactor": 1,
            "rect": { "left": -1920, "top": 0, "right": 0, "bottom": 1080 },
        },
    ])
}

/// A window over the top of the first screen.
fn maximized() -> Value {
    json!({ "monitor": "one", "rect": { "left": 0, "top": 0, "right": 1920, "bottom": 1040 } })
}

/// A setting of the notch, as it comes with all of Seelen's.
fn setting(key: &str, value: Value) -> Value {
    json!({ "byWidget": { "@winloaf/notch": { key: value } } })
}

fn message(id: u32, at: f64) -> Value {
    json!({
        "id": id, "appUmid": "chat", "appName": "Chat", "date": at as i64,
        "content": { "visual": { "binding": { "$value": [
            { "image": { "@src": "https://example.com/face.png" } },
            { "text": { "$value": "Sam" } }, { "text": { "$value": "see you at 7" } },
        ] } }, "@activationType": "Foreground" },
    })
}

fn calls<'a>(todo: &'a [Do], name: &str) -> Vec<&'a Value> {
    let each = todo.iter().filter_map(|d| match d {
        Do::Call { cmd, args, .. } if *cmd == name => Some(args),
        _ => None,
    });
    each.collect()
}

fn outputs(level: f64) -> Value {
    json!([[], [{
        "id": "speakers", "name": "Speakers", "isDefaultMultimedia": true, "volume": 0.5,
        "sessions": [
            { "instanceId": "t1", "appId": "exe:c:\\tunes\\tunes.exe|1", "name": "Tunes", "volume": level },
            { "instanceId": "c1", "appId": "exe:c:\\chat\\chat.exe|2", "name": "Chat", "volume": 0.9 },
        ],
    }]])
}

fn song(umid: &str, owner: &str) -> Value {
    json!([{
        "umid": umid, "title": "Morning Light", "author": "Demo", "owner": { "name": owner },
        "playing": true, "default": true, "availableControls": { "togglePlayPause": true },
    }])
}

/// A song of 3:10, read at 1:00.
fn track(title: &str, playing: bool, at: f64) -> Value {
    json!([{
        "umid": "tunes.exe", "title": title, "author": "Demo", "owner": { "name": "Tunes" },
        "playing": playing, "default": true, "availableControls": { "seek": true },
        "timeline": { "end": 190e9, "position": 60e9, "lastUpdatedTime": (at + 11_644_473_600_000.0) * 1e4 },
    }])
}

/// What the helper reads from a message of the new Discord.
fn details(id: u32) -> Value {
    json!({
        "id": id, "launch": "go/7", "picture": "file:///C:/faces/a%20b.png",
        "input": { "id": "reply", "hint": "Send Message" },
        "buttons": [
            { "name": "Send", "args": "reply/7", "sends": true },
            { "name": "Mark As Read", "args": "read/7", "sends": false },
        ],
    })
}

fn helps<'a>(todo: &'a [Do], name: &str) -> Vec<&'a Value> {
    let each = todo.iter().filter_map(|d| match d {
        Do::Helper { what, body, .. } if *what == name => Some(body),
        _ => None,
    });
    each.collect()
}

#[test]
fn appears_only_when_it_knows_where() {
    let mut notch = Notch::with(json!({}));
    let hide = |when: &str| setting("hide", json!(when));
    assert_eq!(notch.data("settings-changed", hide("never")), []);
    let todo = notch.data("system::monitors-changed", screens(1.5));
    assert_eq!(
        todo[0],
        Do::Ghost(true),
        "it must never block a click first"
    );
    let place = json!({ "rect": { "left": 368.0, "top": 0.0, "right": 1553.0, "bottom": 720.0 } });
    assert_eq!(calls(&todo, "set_self_position"), [&place]);
    let room = json!({ "left": 0, "top": 0, "right": 1920, "bottom": 51 });
    assert_eq!(calls(&todo, "register_app_bar")[0]["rect"], room);
    assert_eq!(todo.last(), Some(&Do::Show(true)));
    // Another bar appeared and Windows moved this one below it.
    assert_eq!(notch.send(json!({ "moved": [368, 32] })).len(), 1);
    assert_eq!(notch.send(json!({ "moved": [368, 0] })), []);
    // Brightness comes with the same event and must not move anything.
    assert_eq!(notch.data("system::monitors-changed", screens(1.5)), []);

    let todo = notch.data("settings-changed", hide("covered"));
    assert_eq!(calls(&todo, "unregister_app_bar").len(), 1);
}

#[test]
fn opens_after_a_moment_and_closes_after_leaving() {
    let mut notch = Notch::new();
    assert_eq!(notch.data("global-mouse-move", json!([400, 5])), []);
    notch.data("global-mouse-move", json!([960, 5]));
    notch.data("global-mouse-move", json!([960, 300]));
    assert_eq!(notch.hover(false), [], "only crossed it");

    notch.data("global-mouse-move", json!([960, 5]));
    let todo = notch.hover(false);
    assert_eq!(todo[0], Do::Ghost(false));
    let todo = notch.act("tab", "Controls", 0.0);
    assert!(todo.contains(&Do::Listen("radio::changed")));

    // The open card is larger than the pill.
    notch.send(json!({ "height": 260 }));
    assert_eq!(notch.data("global-mouse-move", json!([700, 200])), []);
    notch.act("drag", "", 1.0);
    notch.data("global-mouse-move", json!([700, 400]));
    assert_eq!(notch.hover(false), [], "a slider is held");
    notch.act("drag", "", 0.0);
    let todo = notch.hover(false);
    assert_eq!(todo[0], Do::Ghost(true));
    assert!(todo.contains(&Do::Unlisten("radio::changed")));
}

#[test]
fn tucks_away_under_a_window_and_comes_when_called() {
    let mut notch = Notch::new();
    assert_eq!(notch.state(), "");
    let minimized = json!({ "monitor": "one", "isIconic": true, "rect": { "left": 0, "top": 0, "right": 1920, "bottom": 1040 } });
    let lower = json!({ "monitor": "one", "rect": { "left": 500, "top": 200, "right": 1400, "bottom": 900 } });
    notch.data("user::windows-changed", json!([minimized, lower]));
    assert_eq!(notch.state(), "");
    notch.data("user::windows-changed", json!([maximized()]));
    assert_eq!(notch.state(), "tucked");

    // Near the top is not enough, that is where the tabs of a browser are.
    assert_eq!(notch.data("global-mouse-move", json!([960, 15])), []);
    assert_eq!(notch.state(), "tucked");
    // Beside the pill the edge only calls it, as fast as the dock comes.
    let edge = |ms: f64| [Do::After { name: "edge", ms }];
    assert_eq!(notch.data("global-mouse-move", json!([700, 2])), edge(50.0));
    notch.send(json!({ "timer": "edge" }));
    assert_eq!(notch.state(), "");
    let todo = notch.data("global-mouse-move", json!([900, 20]));
    assert!(matches!(todo[..], [Do::After { name: "hover", .. }]));
    notch.hover(false);
    assert_eq!(notch.state(), "open");

    let todo = notch.data("global-mouse-move", json!([900, 900]));
    assert!(matches!(
        todo[..],
        [Do::After {
            name: "hover",
            ms: 200.0
        }]
    ));
    notch.hover(false);
    assert_eq!(notch.state(), "tucked");
    notch.data("global-mouse-move", json!([700, 0]));
    notch.send(json!({ "timer": "edge" }));
    assert_eq!(
        notch.data("global-mouse-move", json!([700, 300])),
        edge(200.0)
    );
    assert_eq!(notch.state(), "", "not at once");
    notch.send(json!({ "timer": "edge" }));
    assert_eq!(notch.state(), "tucked");

    // Whoever makes the dock slower, slows the notch down too.
    let mut settings = setting("hide", json!("never"));
    settings["byWidget"]["@seelen/weg"] = json!({ "delayToShow": 300, "delayToHide": 800 });
    notch.data("settings-changed", settings);
    assert_eq!(notch.state(), "");
    assert_eq!(
        notch.data("global-mouse-move", json!([700, 2])),
        edge(300.0)
    );
    notch.data("user::windows-changed", json!([]));
    notch.data("settings-changed", setting("hide", json!("always")));
    assert_eq!(notch.state(), "tucked");
}

#[test]
fn stays_out_of_the_way_while_a_window_is_dragged_to_the_top() {
    let mut notch = Notch::new();
    notch.data("global-mouse-move", json!([960, 2]));
    let todo = notch.hover(true);
    assert!(matches!(todo[..], [Do::After { name: "hover", .. }]));
    assert_ne!(notch.state(), "open");
    notch.hover(false);
    assert_eq!(notch.state(), "open");
}

#[test]
fn a_new_message_comes_out_and_waits_for_the_pointer() {
    let old = message(1, NOW - 60_000.0);
    let mut notch = Notch::new();
    notch.data("user::windows-changed", json!([maximized()]));
    notch.data("notifications", json!([old]));
    assert_eq!(notch.state(), "tucked", "an old one is not news");
    let todo = notch.data("notifications", json!([old, message(2, NOW)]));
    assert!(matches!(todo[0], Do::After { name: "alert", .. }));
    assert_eq!(notch.state(), "alert");
    let pill = notch.pill();
    assert!(pill.contains("<b>Chat</b>") && !pill.contains("Sam"));
    notch.act("show-text", "", 0.0);
    assert!(notch.pill().contains("<b>Sam</b><span>see you at 7</span>"));

    // Beside it a click belongs to the window below, on it to the message.
    assert!(!notch.app.solid);
    let todo = notch.data("global-mouse-move", json!([960, 50]));
    assert_eq!(todo[0], Do::Ghost(false));
    assert_eq!(notch.hover(false), [], "the card would push it away");
    notch.now += 5_100.0;
    let todo = notch.send(json!({ "timer": "alert" }));
    assert!(matches!(todo[..], [Do::After { name: "alert", .. }]));
    let three = json!([old, message(2, NOW), message(3, notch.now)]);
    notch.data("notifications", three.clone());
    assert!(
        notch.pill().contains(r#"data-arg="2""#),
        "not under a click"
    );

    let todo = notch.data("global-mouse-move", json!([960, 300]));
    assert_eq!(todo[0], Do::Ghost(true));
    notch.send(json!({ "timer": "alert" }));
    assert_eq!(notch.state(), "tucked");
    notch.data("notifications", three);
    assert_eq!(notch.state(), "tucked", "it was there before");

    // The very top still opens the notch, right where the message is.
    notch.data("notifications", json!([message(4, notch.now)]));
    notch.data("global-mouse-move", json!([960, 40]));
    assert_eq!(notch.hover(false), []);
    notch.data("global-mouse-move", json!([960, 1]));
    notch.hover(false);
    assert_eq!(notch.state(), "open");
    assert_eq!(notch.app.tab, Tab::Notifications);
    notch.data("global-mouse-move", json!([960, 900]));
    notch.hover(false);
    assert_eq!(notch.state(), "tucked", "it was seen");

    notch.data("notifications::mode-changed", json!("PriorityOnly"));
    notch.data("notifications", json!([message(5, notch.now)]));
    assert_eq!(notch.state(), "tucked", "do not disturb");
}

#[test]
fn a_clicked_message_opens_its_app_and_lets_go_of_the_mouse() {
    let mut notch = Notch::new();
    notch.data("notifications", json!([message(1, NOW)]));
    notch.data("global-mouse-move", json!([960, 50]));
    let todo = notch.act("note", "1", 0.0);
    assert_eq!(todo[0], Do::Ghost(true));
    assert_eq!(calls(&todo, "notifications_close").len(), 1);
    let opened = calls(&todo, "activate_notification")[0];
    assert_eq!(opened["umid"], "chat");
    assert_eq!(notch.state(), "");
    // Discord cannot be told which message it was.
    let todo = notch.send(json!({ "failed": "opened" }));
    let path = json!({ "path": "shell:AppsFolder\\chat" });
    assert_eq!(calls(&todo, "open_file"), [&path]);
}

#[test]
fn usage_is_read_like_the_task_manager_does() {
    let mut notch = Notch::new();
    let cores = |usage: [f64; 2]| {
        let brand = "AMD Ryzen 9 9900X 12-Core Processor   ";
        json!(usage.map(|usage| json!({ "brand": brand, "usage": usage })))
    };
    notch.data("system::cores-changed", cores([100.0, 100.0]));
    assert!(
        notch.app.cpu.past.is_empty(),
        "Seelen's first one is made up"
    );
    notch.data("system::cores-changed", cores([10.0, 36.0]));
    let gpu = |name: &str, usage: f64, total: f64| json!({ "name": name, "usage": usage, "dedicatedMemoryTotal": total, "dedicatedMemoryUsed": 3.6e9 });
    let small = gpu("AMD Radeon(TM) Graphics", 80.0, 2.1e9);
    let card = gpu("NVIDIA GeForce RTX 5070 Ti", 27.4, 16.8e9);
    notch.data("system::gpus-changed", json!([small, card]));
    notch.data(
        "system::memory-changed",
        json!({ "total": 64e9, "free": 16e9 }),
    );
    // A filter driver repeats what the network card already counted.
    let adapter = json!({ "received": 1.5e6, "transmitted": 2e4 });
    notch.data("system::network-changed", json!([adapter, adapter]));
    notch.open("System");
    let html = notch.app.view();
    for text in [
        "<b>23%</b><span>Ryzen 9 9900X</span>",
        "<em>3.6 of 16.8 GB</em><b>27%</b><span>GeForce RTX 5070 Ti</span>",
        "<b>75%</b><span>48.0 of 64.0 GB</span>",
        "<b>12 Mbps</b><span>160 Kbps up</span>",
    ] {
        assert!(html.contains(text), "missing {text}");
    }
    assert_eq!(
        short_name("Intel(R) Core(TM) i7-13700K CPU @ 3.40GHz"),
        "Core i7-13700K"
    );

    // Full from edge to edge, and one more waiting outside.
    for _ in 0..100 {
        notch.data("system::cores-changed", cores([50.0, 50.0]));
    }
    let html = notch.app.view();
    assert!(html.contains(r#"d="M0.0 15.5L2.5 15.5"#) && html.contains(r#"L102.5 15.5""#));
}

#[test]
fn the_wheel_goes_through_the_tabs_and_stops_at_the_ends() {
    let mut notch = Notch::new();
    notch.open("Music");
    assert_eq!(notch.act("wheel", "", -CLICK), []);
    for (_, name) in &TABS[1..] {
        notch.act("wheel", "", CLICK);
        let title = format!("<h1>{name}</h1>");
        assert!(notch.app.view().contains(&title), "{name} is missing");
    }
    assert_eq!(notch.act("wheel", "", CLICK), []);

    // Crumbs add up, but not over a pause. A fast wheel sends several clicks as one.
    assert_eq!(notch.act("wheel", "", -70.0), []);
    notch.act("wheel", "", -70.0);
    assert_eq!(notch.app.tab, Tab::Timer);
    notch.now += 1000.0;
    assert_eq!(notch.act("wheel", "", -110.0), []);
    notch.act("wheel", "", -3.0 * CLICK);
    assert_eq!(notch.app.tab, Tab::Tray);
}

#[test]
fn makes_way_for_fullscreen_on_its_own_screen_only() {
    let mut notch = Notch::new();
    let window = |monitor: &str, full: bool, at: i64| json!({ "monitor": monitor, "isFullscreen": full, "lastForegroundAt": at });
    let todo = notch.data("user::windows-changed", json!([window("two", true, 9)]));
    assert_eq!(todo, []);
    let behind = json!([window("one", true, 1), window("one", false, 2)]);
    assert_eq!(notch.data("user::windows-changed", behind), []);

    notch.open("Music");
    let front = json!([window("one", true, 3), window("one", false, 2)]);
    let todo = notch.data("user::windows-changed", front);
    assert_eq!(todo[..2], [Do::Ghost(true), Do::Show(false)]);
    let todo = notch.data("user::windows-changed", json!([]));
    assert_eq!(todo, [Do::Show(true)]);
}

#[test]
fn copies_are_erased_until_the_user_wants_them() {
    let copies = json!({ "history": [{ "id": "a", "timestamp": NOW as i64, "content": { "text": "hunter2" } }] });
    let erased = json!({ "id": "a" });
    let mut notch = Notch::new();
    let todo = notch.data("clipboard::data-changed", copies.clone());
    assert_eq!(calls(&todo, "clipboard_delete_entry"), [&erased]);
    notch.open("Clipboard");
    assert!(!notch.app.view().contains("hunter2"));

    let todo = notch.act("keep-copies", "", 0.0);
    assert_eq!(calls(&todo, "clipboard_get_data").len(), 1);
    assert_eq!(notch.data("clipboard::data-changed", copies), []);
    assert!(notch.app.view().contains("hunter2"));

    let todo = notch.act("keep-copies", "", 0.0);
    assert_eq!(calls(&todo, "clipboard_delete_entry"), [&erased]);
    assert!(!notch.app.view().contains("hunter2"));
}

#[test]
fn pictures_are_let_go_with_the_tab() {
    let mut notch = Notch::new();
    notch.act("keep-copies", "", 0.0);
    notch.open("Clipboard");
    let picture = json!({ "history": [{ "id": "p", "content": { "bitmap": "blob:small" } }] });
    notch.data(COPIES.0, picture);
    assert!(notch.app.view().contains(r#"src="blob:small""#));
    let todo = notch.act("tab", "Music", 0.0);
    assert!(todo.contains(&Do::Unlisten(COPIES.0)));
    notch.send(json!({ "timer": "flush" }));
    notch.act("tab", "Clipboard", 0.0);
    // The row is there at once, its picture comes again with the answer.
    let html = notch.app.view();
    assert!(html.contains("<b>Picture</b>") && !html.contains("blob:"));
}

#[test]
fn a_reminder_comes_out_once_and_leads_to_its_day() {
    let remind = |day: i64, text: &str| json!({ "ui": { "act": "remind", "arg": day.to_string(), "text": text } });
    let saved = |todo: &[Do]| {
        let mut all = todo.iter().filter_map(|d| match d {
            Do::Save { key, value } if *key == "reminders" => Some(value.clone()),
            _ => None,
        });
        all.next()
    };
    let mut notch = Notch::new();
    notch.open("Music");
    notch.act("calendar", "", 0.0);
    let today = notch.app.day;
    let html = notch.app.view();
    assert!(
        html.contains("<b>December 2026</b>") && html.contains("<h2>Thursday, December 31</h2>")
    );

    assert!(saved(&notch.send(remind(today, "11am <b>call</b>"))).is_some());
    assert_eq!(saved(&notch.send(remind(today, "  "))), None);
    notch.now += SECOND;
    notch.send(remind(today, "9am is over"));
    notch.now += SECOND;
    notch.send(remind(today, "only a note"));
    let html = notch.app.view();
    assert!(html.contains("<small>11:00 AM</small><b>&lt;b&gt;call&lt;/b&gt;</b>"));
    assert!(html.contains("<small>Note</small><b>only a note</b>"));

    notch.data("global-mouse-move", json!([960, 900]));
    notch.hover(false);
    assert!(!notch.send(json!({ "timer": "tick" })).contains(&Do::Beep));
    notch.now += 7.0 * MINUTE;
    let todo = notch.send(json!({ "timer": "tick" }));
    assert!(todo.contains(&Do::Beep));
    assert_eq!(notch.state(), "alert");
    assert!(
        notch
            .pill()
            .contains("call&lt;/b&gt;</b><span>Reminder</span>")
    );
    assert!(!notch.send(json!({ "timer": "tick" })).contains(&Do::Beep));
    // Windows does not know it, and its next list must not take it away.
    notch.data("notifications", json!([]));
    assert_eq!(notch.app.notes.len(), 1);

    // The notch of another monitor hears of it after the first one rang.
    let value = saved(&todo).unwrap();
    let mut other = Notch::new();
    other.now = notch.now + 50.0;
    other.send(json!({ "saved": { "key": "reminders", "value": value } }));
    assert_eq!(other.state(), "alert");
    // One that starts an hour later does not.
    let mut late = Notch::new();
    late.now = notch.now + 60.0 * MINUTE;
    late.send(json!({ "saved": { "key": "reminders", "value": value } }));
    assert_eq!(late.state(), "");

    notch.act("month", "1", 0.0);
    let id = notch.app.alert.to_string();
    notch.act("note", &id, 0.0);
    assert_eq!(notch.state(), "open");
    assert!(notch.app.view().contains("<h2>Thursday, December 31</h2>"));
    assert!(notch.app.notes.is_empty());
    notch.act("forget-reminder", &id, 0.0);
    assert!(!notch.app.view().contains("&lt;b&gt;call"));
}

#[test]
fn what_was_missed_comes_out_after_a_start() {
    let missed = json!([{ "id": 7, "day": 20_817, "minute": 600, "text": "bins", "rang": 0.0 }]);
    let mut notch = Notch::with(json!({ "reminders": missed.to_string() }));
    notch.data("system::monitors-changed", screens(1.0));
    notch.data("settings-changed", json!({ "dateFormat": "hh:mm A" }));
    assert_eq!(notch.state(), "alert");
}

#[test]
fn what_it_replaces_is_off_unless_the_user_wants_it() {
    let mut notch = Notch::new();
    let todo = notch.data("helper", json!({ "up": true }));
    assert_eq!(helps(&todo, "replace"), [&json!({ "on": true })]);
    let todo = notch.data("settings-changed", setting("replace", json!(false)));
    assert_eq!(helps(&todo, "replace"), [&json!({ "on": false })]);
}

#[test]
fn night_light_and_dark_mode_switch() {
    let mut notch = Notch::new();
    notch.open("Controls");
    let html = notch.app.view();
    assert!(html.contains("Unavailable") && html.contains("go to Security"));
    notch.data("helper", json!({ "up": true }));
    assert!(!notch.app.view().contains("Unavailable"));
    let todo = notch.act("night", "", 0.0);
    assert_eq!(helps(&todo, "night"), [&json!({ "on": true })]);
    let dark = |todo: &[Do]| calls(todo, "set_system_dark_mode").len();
    assert_eq!(dark(&notch.act("dark", "", 0.0)), 1);
}

#[test]
fn a_shortcut_is_chosen_in_the_notch_and_opens_it() {
    let mut notch = Notch::new();
    notch.data("global-mouse-move", json!([960, 900]));
    let bind = |action: &str, key: u32, mods: &str| json!({ "ui": { "act": "bind", "arg": action, "value": key, "text": mods } });
    assert_eq!(notch.app.keys_of("screenshot").unwrap(), "Win + Shift + S");
    let todo = notch.send(bind("tab Mixer", 0x4d, "3"));
    let all = json!({ "all": [{ "name": "tab Mixer", "mods": 3, "key": 0x4d }] });
    assert_eq!(helps(&todo, "shortcuts"), [&all]);
    assert!(notch.app.view().contains("Mixer\nCtrl + Alt + M"));
    // A letter alone is for typing, and nobody else makes up actions.
    assert_eq!(notch.send(bind("night", 0x4d, "0")), []);
    assert_eq!(notch.send(bind("reply", 0x4d, "3")), []);

    notch.act("fire", "tab Mixer", 0.0);
    assert_eq!(notch.state(), "open");
    assert!(notch.app.view().contains("<h1>Mixer</h1>"));
    // It stays although the pointer is elsewhere, until it was on it.
    notch.data("global-mouse-move", json!([961, 900]));
    notch.hover(false);
    assert_eq!(notch.state(), "open");
    notch.act("fire", "tab Mixer", 0.0);
    assert_eq!(notch.state(), "");
    notch.act("fire", "tab Mixer", 0.0);
    notch.send(json!({ "timer": "called" }));
    assert_eq!(notch.state(), "");
    // The pointer is on the other monitor, whose notch opens.
    notch.data("global-mouse-move", json!([-100, 500]));
    assert_eq!(notch.act("fire", "tab Mixer", 0.0), []);
    assert_eq!(notch.act("fire", "night", 0.0), []);

    // The same keys for something else move there.
    notch.send(bind("night", 0x4d, "3"));
    assert_eq!(notch.app.keys_of("tab Mixer"), None);
    notch.data("shortcuts", json!({ "taken": ["night"] }));
    notch.open("Shortcuts");
    assert!(notch.app.view().contains("keys taken"));
    notch.send(bind("night", 0, "0"));
    assert!(notch.app.shortcuts.is_empty());
}

#[test]
fn fast_presses_show_at_once_and_the_last_one_stays() {
    let mut notch = Notch::new();
    notch.open("Controls");
    let radios = |on: bool| json!([{ "kind": "WiFi", "isEnabled": on }]);
    notch.data("radio::changed", radios(true));
    let sent = |todo: &[Do]| -> Vec<bool> {
        let all = calls(todo, "set_radios_state").into_iter();
        all.map(|args| args["enabled"] == true).collect()
    };
    let shows = |notch: &Notch, on: bool| {
        notch.app.view().contains(if on {
            "toggle wifi on"
        } else {
            "toggle wifi\""
        })
    };

    // Off, on, off: only the first goes out, and each press shows.
    assert_eq!(sent(&notch.act("radio", "WiFi", 0.0)), [false]);
    assert!(shows(&notch, false));
    assert!(sent(&notch.act("radio", "WiFi", 0.0)).is_empty() && shows(&notch, true));
    assert!(sent(&notch.act("radio", "WiFi", 0.0)).is_empty() && shows(&notch, false));
    // A late word about before changes nothing. Once the first arrived, there is nothing left to do.
    assert!(sent(&notch.data("radio::changed", radios(true))).is_empty() && shows(&notch, false));
    assert!(sent(&notch.data("radio::changed", radios(false))).is_empty() && shows(&notch, false));

    // On, off: the second follows as soon as the first arrived.
    assert_eq!(sent(&notch.act("radio", "WiFi", 0.0)), [true]);
    notch.act("radio", "WiFi", 0.0);
    assert_eq!(sent(&notch.data("radio::changed", radios(true))), [false]);
    notch.data("radio::changed", radios(false));
    assert!(notch.app.switches.is_empty());

    // One that Windows refuses goes back.
    notch.act("radio", "WiFi", 0.0);
    assert!(shows(&notch, true));
    notch.now += SETTLE;
    assert!(sent(&notch.send(json!({ "timer": "settle" }))).is_empty());
    assert!(shows(&notch, false));

    // The helper's answers about night light arrive the same way.
    let night = |todo: &[Do]| -> Vec<bool> {
        helps(todo, "night")
            .iter()
            .map(|b| b["on"] == true)
            .collect()
    };
    assert_eq!(night(&notch.act("night", "", 0.0)), [true]);
    notch.act("night", "", 0.0);
    assert_eq!(night(&notch.data("night-light", json!(true))), [false]);
    notch.data("night-light", json!(false));
    notch.act("night", "", 0.0);
    notch.send(json!({ "failed": "night-light" }));
    assert!(!notch.app.on("night"));
}

#[test]
fn message_text_stays_hidden_until_asked_for() {
    let note = |id: u32| message(id, NOW + 1.0);
    let mut notch = Notch::new();
    notch.data("notifications", json!([note(1), note(2)]));
    assert!(notch.app.view().contains(r#"class="dot on""#));
    notch.now += 60_000.0;
    notch.send(json!({ "timer": "alert" }));
    notch.open("Notifications");
    assert!(
        notch.app.view().contains(r#"class="dot on""#),
        "going past is not looking"
    );
    notch.send(json!({ "timer": "seen" }));
    let html = notch.app.view();
    assert!(!html.contains(r#"class="dot on""#));
    assert!(html.contains("<b>2 notifications</b>"));
    assert!(!html.contains("Sam") && !html.contains("at 7"));
    assert_eq!(
        calls(&notch.act("dismiss", "chat", 0.0), "notifications_close").len(),
        2
    );

    notch.act("show-text", "", 0.0);
    let html = notch.app.view();
    assert!(html.contains("<b>Sam</b><span>see you at 7</span>"));
    assert!(
        !html.contains("example.com"),
        "pictures from the web are not loaded"
    );
    assert_eq!(
        calls(&notch.act("dismiss", "1", 0.0), "notifications_close").len(),
        1
    );
}

#[test]
fn a_message_the_app_takes_back_stays_until_it_is_read() {
    let note = |id: u32, app: &str| json!({ "id": id, "appUmid": app, "appName": app, "date": NOW as i64 });
    let mut notch = Notch::new();
    let count = |notch: &Notch| notch.app.notes.len();
    notch.data(
        "notifications",
        json!([note(1, "chat"), note(2, "chat"), note(3, "mail")]),
    );
    notch.now += 5_000.0;
    notch.data("notifications", json!([]));
    assert_eq!(count(&notch), 3);

    // Windows does not have it any more, so there is nothing to close there.
    let todo = notch.act("dismiss", "1", 0.0);
    assert_eq!(
        todo,
        [Do::Save {
            key: "done",
            value: "1".into()
        }]
    );
    notch.data("global-focus-changed", json!({ "umid": "chat" }));
    assert_eq!(count(&notch), 1, "opening the app counts as reading");
    // Dismissed on the other screen.
    notch.send(json!({ "saved": { "key": "done", "value": "3" } }));
    assert_eq!(count(&notch), 0);

    // Gone much later means it was read somewhere, and a dismissed one must not come back.
    notch.data("notifications", json!([note(4, "mail")]));
    notch.now += 60_000.0;
    notch.data("notifications", json!([]));
    assert_eq!(count(&notch), 0);
    let fresh = json!([{ "id": 5, "appUmid": "mail", "date": notch.now as i64 }]);
    notch.data("notifications", fresh.clone());
    assert_eq!(
        calls(&notch.act("dismiss", "5", 0.0), "notifications_close").len(),
        1
    );
    notch.data("notifications", fresh);
    notch.data("notifications", json!([]));
    assert_eq!(count(&notch), 0);
}

#[test]
fn text_from_other_programs_cannot_become_html() {
    let bad = r#""'><img src=x onerror=alert(1)>"#;
    let mut notch = Notch::new();
    let window =
        json!({ "byWidget": { "@winloaf/notch": { "accent": bad, "card": "red;x:url(//e)" } } });
    notch.data("settings-changed", window);
    let player = json!({ "umid": bad, "title": bad, "author": bad, "thumbnail": bad, "owner": { "name": bad } });
    notch.data("media-sessions", json!([player, player]));
    let note = json!({
        "id": 1, "appUmid": bad, "appName": bad,
        "content": { "visual": { "binding": { "$value": [{ "text": { "$value": bad } }, { "text": { "$value": bad } }] } } },
    });
    notch.data("notifications", json!([note]));
    let tray = json!([{ "sessionId": bad, "tooltip": bad, "executablePath": bad, "iconPath": bad, "iconImageHash": bad, "isVisible": true, "isGlyph": true }]);
    let session = json!({ "instanceId": bad, "appId": bad, "name": bad, "iconPath": bad });
    let device = |main: bool, app: &str| json!({ "id": format!("{bad}{main}"), "name": bad, "isDefaultMultimedia": main, "sessions": [session, { "appId": app, "name": bad }] });
    let offers = json!({
        "id": 1, "launch": bad, "picture": format!("file:///{bad}"), "input": { "id": bad, "hint": bad },
        "buttons": [{ "name": bad, "args": bad, "sends": true }, { "name": bad, "args": bad, "sends": false }],
    });
    notch.data("message", offers);
    notch.app.replying = 1;
    let copy = |content: Value| json!({ "id": bad, "content": content });
    let copies = json!({ "history": [
        copy(json!({ "text": bad })), copy(json!({ "webLink": bad })), copy(json!({ "files": [bad] })),
        copy(json!({ "bitmap": format!("blob:{bad}") })),
    ] });
    notch.act("show-text", "", 0.0);
    notch.act("keep-copies", "", 0.0);
    notch.data("system-tray::changed", tray);
    notch.data(
        "media::devices",
        json!([[], [device(true, "a"), device(false, "b")]]),
    );
    notch.data("clipboard::data-changed", copies);
    for (_, tab) in TABS {
        notch.open(tab);
        let part = json!([{ "brand": bad, "name": bad, "usage": 1 }]);
        notch.data("system::cores-changed", part.clone());
        notch.data("system::gpus-changed", part);
        let html = notch.app.view();
        assert!(!html.contains("<img src=x"), "{tab} let it through");
        assert!(
            !html.contains("url(//"),
            "{tab} took a color that is not one"
        );
    }
    assert!(
        notch.app.view().contains("#dcc197"),
        "a bad color falls back"
    );
    notch.data("global-mouse-move", json!([960, 900]));
    notch.hover(false);
    let fresh = json!([{ "id": 9, "appUmid": bad, "appName": bad, "date": notch.now as i64 }]);
    notch.data("notifications", fresh);
    assert_eq!(notch.state(), "alert");
    assert!(!notch.app.view().contains("<img src=x"));
}

#[test]
fn the_slider_moves_the_player_and_ignores_late_echoes() {
    let mut notch = Notch::new();
    notch.data("media-sessions", song("tunes.exe", "Tunes"));
    notch.open("Music");
    notch.data("media::devices", outputs(0.8));
    let todo = notch.act("volume", "player", 30.0);
    let set = json!({ "deviceId": "speakers", "sessionId": "t1", "level": 0.3 });
    assert_eq!(calls(&todo, "set_volume_level"), [&set]);
    notch.data("media::devices", outputs(0.7));
    assert!(
        notch.app.view().contains(r#"value="30""#),
        "it would jump back"
    );
    notch.now += 1000.0;
    notch.send(json!({ "timer": "tick" }));
    assert!(notch.app.view().contains(r#"value="70""#));

    // Windows has no volume for this one, so it is the PC's.
    notch.data("media-sessions", song("radio.exe", "Radio"));
    let todo = notch.act("volume", "player", 40.0);
    let set = json!({ "deviceId": "speakers", "sessionId": null, "level": 0.4 });
    assert_eq!(calls(&todo, "set_volume_level"), [&set]);
}

/// The speakers' volume, and whether the microphone is off.
fn sound(id: &str, volume: f64, muted: bool, mic_off: bool) -> Value {
    let mic = json!({ "id": "mic", "isDefaultMultimedia": true, "muted": mic_off });
    json!([[mic], [{ "id": id, "isDefaultMultimedia": true, "volume": volume, "muted": muted }]])
}

#[test]
fn what_plays_stays_in_sight_over_a_window() {
    let mut notch = Notch::new();
    notch.data("user::windows-changed", json!([maximized()]));
    let todo = notch.data("media-sessions", track("One", true, NOW));
    assert_eq!(todo, [], "it was playing before");
    assert_eq!(notch.state(), "mini");
    assert!(notch.pill().contains("--w:78px;--t:28px"));
    // The pointer opens it when it rests there, at the very top right away. Beside it only the
    // top does.
    assert_eq!(notch.data("global-mouse-move", json!([1010, 20])), []);
    let rest = |ms: f64| Do::After { name: "hover", ms };
    let todo = notch.data("global-mouse-move", json!([980, 20]));
    assert_eq!(todo, [rest(REST)]);
    let todo = notch.data("global-mouse-move", json!([980, 3]));
    assert_eq!(todo.last(), Some(&rest(50.0)));
    notch.data("global-mouse-move", json!([980, 900]));

    // The next song says its name for a moment.
    let todo = notch.data("media-sessions", track("Two", true, NOW));
    assert!(matches!(todo[..], [Do::After { name: "song", .. }]));
    assert_eq!(notch.state(), "news");
    assert!(notch.pill().contains("<b>Two</b><span>Demo</span>"));
    let todo = notch.data("global-mouse-move", json!([1090, 40]));
    assert_eq!(todo, [rest(REST)]);
    notch.data("global-mouse-move", json!([980, 900]));
    notch.now += PEEK + 20.0;
    notch.send(json!({ "timer": "song" }));
    assert_eq!(notch.state(), "mini");
    assert_eq!(notch.data("media-sessions", track("Two", true, NOW)), []);
    notch.data("media-sessions", track("Three", true, NOW));
    let todo = notch.data("media-sessions", track("Three", false, NOW));
    assert!(matches!(todo[..], [Do::After { name: "breath", .. }]));
    assert_eq!(notch.state(), "news", "between two songs players stop");
    notch.data("media-sessions", json!([]));
    assert!(notch.pill().contains("<b>Three</b>"), "or leave");
    notch.now += BREATH;
    notch.send(json!({ "timer": "breath" }));
    assert_eq!(notch.state(), "tucked", "paused");
    notch.now += PEEK;

    notch.data("media-sessions", track("Three", true, NOW));
    notch.data("settings-changed", setting("hide", json!("always")));
    assert_eq!(notch.state(), "tucked");
    notch.data("settings-changed", setting("hide", json!("covered")));
    let game = json!([{ "monitor": "one", "isFullscreen": true, "lastForegroundAt": 1, "rect": { "left": 0, "top": 0, "right": 1920, "bottom": 1080 } }]);
    assert_eq!(notch.data("user::windows-changed", game), [Do::Show(false)]);
    assert_eq!(notch.data("media-sessions", track("Four", true, NOW)), []);
}

#[test]
fn the_time_bar_moves_and_jumps_when_it_is_let_go() {
    let mut notch = Notch::new();
    notch.data("media-sessions", track("One", true, NOW - 5_250.0));
    let todo = notch.open("Music");
    let last = |todo: &[Do]| match todo.last() {
        Some(Do::After { name: "tick", ms }) => ms.round(),
        other => panic!("{other:?}"),
    };
    assert_eq!(todo, [], "it is there already");
    assert_eq!(last(&notch.send(json!({ "timer": "tick" }))), 755.0);
    let bar = |notch: &Notch, at: &str| notch.app.view().contains(&format!("<span>{at}</span>"));
    assert!(bar(&notch, "1:05") && bar(&notch, "3:10"));
    notch.now += 755.0;
    assert_eq!(last(&notch.send(json!({ "timer": "tick" }))), 1000.0);
    assert!(bar(&notch, "1:06"));

    notch.act("drag", "", 1.0);
    assert_eq!(notch.act("seek", "", 120.0), [], "not while it is held");
    assert!(bar(&notch, "2:00"));
    let todo = notch.act("drag", "", 0.0);
    let there = json!({ "id": "tunes.exe", "position": 120_000_000_000_i64 });
    assert_eq!(calls(&todo, "media_seek"), [&there]);
    notch.now += 3_000.0;
    notch.send(json!({ "timer": "tick" }));
    assert!(bar(&notch, "2:03"));
    // Players that stopped reporting do not run past the end.
    notch.now += 900_000.0;
    notch.send(json!({ "timer": "tick" }));
    assert!(notch.app.view().contains(r#"max="190""#) && !bar(&notch, "17:03"));

    let mut stream = track("Live", true, NOW);
    stream[0]["timeline"] = json!({ "end": 0, "position": 0 });
    notch.data("media-sessions", stream);
    assert!(!notch.app.view().contains(r#"data-act="seek""#));
}

#[test]
fn the_helper_hears_whose_beat_to_follow() {
    let mut notch = Notch::new();
    notch.data("media-sessions", track("One", true, NOW));
    let up = json!({ "up": true });
    let todo = notch.data("helper", up.clone());
    assert!(helps(&todo, "beat").is_empty());
    let todo = notch.data("media::devices", outputs(0.8));
    assert_eq!(helps(&todo, "beat"), [&json!({ "session": "t1" })]);
    assert_eq!(notch.data("media::devices", outputs(0.8)), []);
    // It was started again.
    notch.data("helper", json!({}));
    assert_eq!(helps(&notch.data("helper", up), "beat").len(), 1);
    let todo = notch.data("media-sessions", track("One", false, NOW));
    assert_eq!(helps(&todo, "beat").len(), 0);
    notch.now += BREATH;
    let todo = notch.send(json!({ "timer": "breath" }));
    assert_eq!(helps(&todo, "beat"), [&json!({ "session": "" })]);
}

#[test]
fn a_message_can_be_answered_where_it_shows() {
    let mut notch = Notch::new();
    let todo = notch.data("notifications", json!([message(7, NOW)]));
    let lines = json!({ "id": 7, "app": "chat", "lines": ["Sam", "see you at 7"] });
    assert_eq!(helps(&todo, "message"), [&lines]);
    assert_eq!(notch.data("message", Value::Null), []);
    notch.data("message", details(7));
    let tall = |notch: &Notch, t: &str| notch.pill().contains(&format!("--t:{t}px"));
    notch.data("global-mouse-move", json!([960, 50]));
    notch.send(json!({ "timer": "tick" }));
    assert!(tall(&notch, "108") && notch.pill().contains("Show text to reply"));
    assert!(!notch.pill().contains(r#"class="reply""#));
    assert!(!notch.pill().contains("faces"), "that would say who wrote");
    notch.act("show-text", "", 0.0);
    assert!(notch.pill().contains("faces%5Ca%20b.png"));
    assert!(tall(&notch, "150"));

    // While something is typed it stays, wherever the pointer is and whatever else comes.
    notch.act("typing", "", 1.0);
    notch.data("global-mouse-move", json!([960, 900]));
    notch.send(json!({ "timer": "alert" }));
    notch.data("notifications", json!([message(8, NOW), message(7, NOW)]));
    assert_eq!(notch.state(), "alert");
    assert!(tall(&notch, "150") && notch.pill().contains(r#"data-arg="7""#));
    notch.data("global-mouse-move", json!([960, 2]));
    assert_eq!(notch.hover(false), [], "the card would cover it");
    assert_eq!(notch.reply("7", "  "), []);
    let todo = notch.reply("7", "on my way");
    let sent = json!({ "app": "chat", "args": "reply/7", "inputs": { "reply": "on my way" } });
    assert_eq!(helps(&todo, "press"), [&sent]);
    assert_eq!(notch.reply("7", "on my way"), [], "Enter twice");
    notch.send(json!({ "failed": "replied" }));
    assert_eq!(notch.state(), "alert", "the text is still there");
    assert!(notch.pill().contains("Try again"));
    assert_eq!(notch.reply("7", "on my way").len(), 1);
    let todo = notch.data("replied", json!({ "done": true }));
    assert_eq!(calls(&todo, "notifications_close").len(), 1);
    assert_eq!(notch.state(), "");
}

#[test]
fn the_card_waits_for_a_reply() {
    let mut notch = Notch::with(json!({ "showText": "1" }));
    notch.data("system::monitors-changed", screens(1.0));
    notch.data("settings-changed", json!({}));
    notch.data("notifications", json!([message(7, NOW)]));
    notch.data("message", details(7));
    notch.open("Notifications");
    assert!(!notch.app.view().contains(r#"class="reply""#));
    notch.act("answer", "7", 0.0);
    assert!(notch.app.view().contains(r#"class="reply""#));
    notch.act("typing", "", 1.0);
    notch.data("global-mouse-move", json!([960, 900]));
    notch.hover(false);
    assert_eq!(notch.state(), "open");
    let todo = notch.act("typing", "", 0.0);
    assert!(matches!(todo[..], [Do::After { name: "hover", .. }]));
    notch.hover(false);
    assert_eq!(notch.state(), "");
}

#[test]
fn a_click_goes_where_the_message_says() {
    let mut notch = Notch::new();
    notch.data("notifications", json!([message(7, NOW), message(8, NOW)]));
    for id in [7, 8] {
        notch.data("message", details(id));
    }
    let todo = notch.act("press", "8 1", 0.0);
    let read = json!({ "app": "chat", "args": "read/7", "inputs": {} });
    assert_eq!(helps(&todo, "press"), [&read]);
    assert_eq!(notch.act("press", "8 9", 0.0), []);
    let todo = notch.act("note", "7", 0.0);
    assert_eq!(helps(&todo, "press")[0]["args"], "go/7");
    assert_eq!(calls(&todo, "activate_notification").len(), 0);
    // Without a program to take it, the app is at least opened.
    let todo = notch.send(json!({ "failed": "opened" }));
    assert_eq!(calls(&todo, "open_file").len(), 1);
    notch.data("notifications", json!([]));
    assert!(notch.app.details.is_empty());
}

#[test]
fn a_volume_changed_elsewhere_shows_for_a_moment() {
    let mut notch = Notch::new();
    let hear = |notch: &mut Notch, id: &str, volume: f64, muted: bool| {
        notch.data("media::devices", sound(id, volume, muted, false))
    };
    notch.data("user::windows-changed", json!([maximized()]));
    assert_eq!(
        hear(&mut notch, "speakers", 0.5, false),
        [],
        "the first time"
    );
    assert_eq!(
        hear(&mut notch, "speakers", 0.501, false),
        [],
        "not even 1%"
    );
    let todo = hear(&mut notch, "speakers", 0.52, false);
    assert!(matches!(todo[..], [Do::After { name: "level", .. }]));
    assert_eq!(notch.state(), "volume");
    assert!(notch.pill().contains(r#"width:52%"></u></span><b>52</b>"#));
    notch.now += LEVEL + 20.0;
    notch.send(json!({ "timer": "level" }));
    assert_eq!(notch.state(), "tucked");
    hear(&mut notch, "speakers", 0.52, true);
    assert!(notch.pill().contains("level quiet"));
    notch.now += 5_000.0;
    let todo = hear(&mut notch, "headset", 0.9, false);
    assert_eq!(todo, [sonar(json!({}))], "another device is not louder");

    // The slider in the card shows it already, on every monitor.
    notch.open("Controls");
    let todo = notch.act("volume", "pc", 40.0);
    assert!(matches!(todo.last(), Some(Do::Save { key: "own", .. })));
    assert_eq!(
        notch.act("volume", "pc", 41.0).len(),
        1,
        "said once is enough"
    );
    let mut other = Notch::new();
    hear(&mut other, "headset", 0.9, false);
    other.send(json!({ "saved": { "key": "own", "value": "1" } }));
    assert_eq!(hear(&mut other, "headset", 0.4, false), []);
    other.now += 1_500.0;
    assert_eq!(hear(&mut other, "headset", 0.5, false).len(), 1);
}

#[test]
fn with_sonar_its_own_volume_is_the_one() {
    let mut notch = Notch::new();
    let says =
        |level: i32, key: bool| json!({ "volume": { "level": level, "muted": false }, "key": key });
    notch.data("media::devices", sound("sonar", 1.0, false, false));
    assert_eq!(notch.data("helper", says(76, false)), []);
    // For every key Windows goes down and Sonar pulls it up again.
    for volume in [0.98, 1.0] {
        let todo = notch.data("media::devices", sound("sonar", volume, false, false));
        assert_eq!(todo, []);
    }
    let todo = notch.data("helper", says(74, true));
    assert!(matches!(todo[..], [Do::After { name: "level", .. }]));
    assert!(notch.pill().contains("<b>74</b>"));

    notch.open("Controls");
    assert!(notch.app.view().contains(r#"value="74""#));
    assert_eq!(
        notch.data("helper", says(72, true)),
        [],
        "the slider shows it"
    );
    let todo = notch.act("volume", "pc", 40.0);
    assert_eq!(todo, [sonar(json!({ "level": 40.0 }))]);
    let todo = notch.act("mute", "pc", 0.0);
    assert_eq!(todo[0], sonar(json!({ "muted": true })));
    // Without the helper only Windows' volume is left.
    notch.data("helper", json!({}));
    notch.now += 1_000.0;
    notch.send(json!({ "timer": "tick" }));
    assert!(notch.app.view().contains(r#"value="100""#));
}

#[test]
fn the_volume_comes_over_a_fullscreen_program_and_goes_again() {
    let mut notch = Notch::new();
    let game = json!([{ "monitor": "one", "isFullscreen": true, "lastForegroundAt": 1, "rect": { "left": 0, "top": 0, "right": 1920, "bottom": 1080 } }]);
    let todo = notch.data("user::windows-changed", game);
    assert_eq!(todo, [Do::Show(false)]);
    notch.data("notifications", json!([message(1, NOW)]));
    notch.data("media::devices", sound("speakers", 0.5, false, false));
    let todo = notch.data("media::devices", sound("speakers", 0.6, false, false));
    assert_eq!(todo.last(), Some(&Do::Show(true)));
    assert!(notch.pill().contains(r#"data-key="volume""#));
    notch.now += LEVEL + 20.0;
    let todo = notch.send(json!({ "timer": "level" }));
    assert!(matches!(todo[..], [Do::After { name: "level", .. }]));
    assert_eq!(notch.state(), "tucked", "it slides away first");
    notch.now += AWAY + 20.0;
    assert_eq!(notch.send(json!({ "timer": "level" })), [Do::Show(false)]);
}

#[test]
fn a_muted_microphone_stays_in_sight() {
    let mut notch = Notch::new();
    let red = r#"<i class="off">"#;
    notch.data("media::devices", sound("speakers", 0.5, false, false));
    assert!(!notch.pill().contains(red));
    notch.data("media::devices", sound("speakers", 0.5, false, true));
    assert!(notch.pill().contains(red) && notch.pill().contains("10:53 AM"));
    notch.data("user::windows-changed", json!([maximized()]));
    assert_eq!(notch.state(), "badge");
    assert!(!notch.pill().contains("10:53 AM"));
    // It is only a sign: the pointer reaches the notch as if it were not there.
    assert_eq!(notch.data("global-mouse-move", json!([960, 12])), []);
    notch.data("media::devices", sound("speakers", 0.5, false, false));
    assert_eq!(notch.state(), "tucked");
}

#[test]
fn the_closed_notch_can_show_the_load() {
    let mut notch = Notch::new();
    assert_eq!(notch.data("global-mouse-move", json!([1080, 20])).len(), 1);
    notch.data("global-mouse-move", json!([1080, 900]));
    notch.data("settings-changed", setting("beside", json!("load")));
    let cores = json!([{ "brand": "Demo", "usage": 23 }]);
    notch.data("system::cores-changed", cores);
    notch.data(
        "system::gpus-changed",
        json!([{ "name": "Demo", "usage": 7 }]),
    );
    let pill = notch.pill();
    assert!(pill.contains("CPU 23%") && pill.contains("GPU 7%") && !pill.contains("Thu 31"));
    assert!(pill.contains("--w:274px"));
    // It is wider now, and takes the pointer there too.
    assert_eq!(notch.data("global-mouse-move", json!([1080, 20])).len(), 2);
}

#[test]
fn a_timer_counts_pauses_and_rings_once() {
    let mut notch = Notch::new();
    let todo = notch.act("start-timer", "5", 0.0);
    assert!(matches!(&todo[0], Do::Save { key: "timer", .. }));
    let next = |todo: &[Do]| match todo.last() {
        Some(Do::After { name: "tick", ms }) => *ms,
        other => panic!("{other:?}"),
    };
    assert_eq!(next(&todo), 1005.0);
    assert!(notch.app.view().contains(">5:00<"));

    notch.now += 60_000.0;
    let todo = notch.act("pause-timer", "", 0.0);
    let Do::Save { value: paused, .. } = &todo[0] else {
        panic!("{todo:?}");
    };
    notch.now += 60_000.0;
    assert!(notch.app.view().contains(">4:00<"));
    notch.act("pause-timer", "", 0.0);
    notch.now += 240_000.0;
    let todo = notch.send(json!({ "timer": "tick" }));
    assert_eq!(todo[0], Do::Beep);
    assert!(notch.app.view().contains("Time&#39;s up") || notch.app.view().contains("Time's up"));
    assert!(!notch.send(json!({ "timer": "tick" })).contains(&Do::Beep));

    // Another screen shows the same one. One that ended long ago stays silent.
    let mut other = Notch::with(json!({ "timer": paused }));
    assert!(other.app.view().contains(">4:00<"));
    let old = json!({ "end": NOW - 60_000.0, "left": 0, "total": 60_000 }).to_string();
    let todo = other.send(json!({ "saved": { "key": "timer", "value": old } }));
    assert!(!todo.contains(&Do::Beep));
}

#[test]
fn the_clock_follows_the_zone_and_the_format() {
    let mut notch = Notch::new();
    assert!(notch.app.view().contains("<b>10:53 AM</b>"));
    assert!(notch.pill().contains("Thu 31"));
    assert!(notch.app.view().contains(">Thu, Dec 31</button>"));
    notch.data("settings-changed", json!({ "dateFormat": "HH:mm" }));
    notch.now += 13.0 * 60.0 * MINUTE + 7.0 * MINUTE;
    notch.send(json!({ "timer": "tick" }));
    assert!(notch.app.view().contains("<b>00:00</b>"));
    assert!(notch.pill().contains("Fri 1"));
    assert!(notch.app.view().contains(">Fri 1 Jan</button>"));
    // 29 February 2028, noon UTC.
    notch.now = 1_835_438_400_000.0;
    notch.send(json!({ "timer": "tick" }));
    assert!(notch.app.view().contains("Tue 29 Feb"));
}

#[test]
fn unreadable_messages_are_reported_without_their_content() {
    let mut notch = Notch::new();
    let todo = notch.data("notifications", json!("a private message"));
    assert_eq!(todo, [Do::Log("could not read notifications".into())]);
}
