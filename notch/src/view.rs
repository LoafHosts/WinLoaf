//! The notch as HTML. The page compares it with what is on screen and changes the difference.
//!
//! Titles, names and messages come from other programs, and this page can control the PC.
//! Every one of them has to go through `e`.

use super::*;
use calendar::{DAYS, MONTHS};
use std::fmt::Write;

/// The clipboard's filters.
pub const KINDS: [(&str, Option<Kind>); 5] = [
    ("All", None),
    ("Text", Some(Kind::Text)),
    ("Links", Some(Kind::Link)),
    ("Pictures", Some(Kind::Picture)),
    ("Files", Some(Kind::Files)),
];
const BARS: &str = r#"<span class="bars"><u></u><u></u><u></u><u></u></span>"#;
const NO_HELPER: &str = "The notch's helper is not running. Open Seelen UI's settings, go to Security, and let WinLoaf Notch open files.";
/// More rows than anyone scrolls through, few enough to stay quick.
const ROWS: usize = 40;

/// Glyphs of Windows' own icon font.
mod glyph {
    pub const MUSIC: char = '\u{e8d6}';
    pub const BELL: char = '\u{ea8f}';
    pub const CONTROLS: char = '\u{e9e9}';
    pub const VOLUME: char = '\u{e767}';
    pub const MUTED: char = '\u{e74f}';
    pub const SYSTEM: char = '\u{e9d9}';
    pub const CPU: char = '\u{e950}';
    pub const GPU: char = '\u{f211}';
    pub const MEMORY: char = '\u{e964}';
    pub const NETWORK: char = '\u{e8cb}';
    pub const GRID: char = '\u{f0e2}';
    pub const CLIPBOARD: char = '\u{e77f}';
    pub const RECORD: char = '\u{e7c8}';
    pub const CLOCK: char = '\u{e823}';
    pub const SETTINGS: char = '\u{e713}';
    pub const PREVIOUS: char = '\u{f8ac}';
    pub const NEXT: char = '\u{f8ad}';
    pub const PAUSE: char = '\u{f8ae}';
    pub const PLAY: char = '\u{f5b0}';
    pub const WIFI: char = '\u{e701}';
    pub const BLUETOOTH: char = '\u{e702}';
    pub const BRIGHTNESS: char = '\u{e706}';
    pub const NIGHT: char = '\u{f08c}';
    pub const MOON: char = '\u{e708}';
    pub const QUIET: char = '\u{e7ed}';
    pub const MIC: char = '\u{e720}';
    pub const MIC_OFF: char = '\u{f781}';
    pub const LOCK: char = '\u{e72e}';
    pub const POWER: char = '\u{e7e8}';
    pub const PIN: char = '\u{e718}';
    pub const PINNED: char = '\u{e840}';
    pub const CLOSE: char = '\u{e711}';
    pub const REPLY: char = '\u{e97a}';
    pub const COPY: char = '\u{e8c8}';
    pub const LINK: char = '\u{e71b}';
    pub const PICTURE: char = '\u{eb9f}';
    pub const FOLDER: char = '\u{e8b7}';
    pub const SNIP: char = '\u{f7ed}';
    pub const LEFT: char = '\u{e76b}';
    pub const RIGHT: char = '\u{e76c}';
    pub const KEYS: char = '\u{e765}';
}

/// Text from outside, safe inside elements and quoted attributes.
fn e(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            _ => safe.push(c),
        }
    }
    safe
}

/// A color from the settings, or `other` if it is not one.
fn color<'a>(value: &'a str, other: &'a str) -> &'a str {
    let digits = value.strip_prefix('#').unwrap_or_default();
    let fine = matches!(digits.len(), 3 | 4 | 6 | 8);
    if fine && digits.chars().all(|c| c.is_ascii_hexdigit()) {
        value
    } else {
        other
    }
}

fn button(class: &str, act: &str, arg: &str, title: &str, inside: &str) -> String {
    format!(
        r#"<button class="{class}" data-act="{act}" data-arg="{}" data-tip="{t}" aria-label="{t}">{inside}</button>"#,
        e(arg),
        t = e(title),
    )
}

fn chip(on: bool, act: &str, arg: &str, label: &str) -> String {
    let on = if on { " on" } else { "" };
    format!(
        r#"<button class="chip{on}" data-act="{act}" data-arg="{}">{}</button>"#,
        e(arg),
        e(label),
    )
}

fn slider(act: &str, arg: &str, label: &str, value: f64) -> String {
    let value = value.round();
    // `data-skin` lets the mouse wheel move it, Seelen handles that for its own sliders.
    format!(
        r#"<input type="range" data-skin="notch" min="0" max="100" data-act="{act}" data-arg="{}" aria-label="{}" value="{value}">"#,
        e(arg),
        e(label),
    )
}

fn empty(icon: char, title: &str, text: &str) -> String {
    format!(r#"<div class="empty"><i>{icon}</i><b>{title}</b><p>{text}</p></div>"#)
}

fn cover(player: &Player) -> Option<String> {
    let path = player.thumbnail.as_deref()?;
    Some(format!(r#"<img src="{}" alt="">"#, asset(path)))
}

fn small_cover(player: &Player) -> String {
    cover(player).unwrap_or_else(|| format!("<i>{}</i>", glyph::MUSIC))
}

fn off() -> String {
    format!(r#"<i class="off">{}</i>"#, glyph::MIC_OFF)
}

/// "3:07" or "1:02:07"
fn span(seconds: f64) -> String {
    let s = seconds as i64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl App {
    pub fn view(&self) -> String {
        let usual = Config::default();
        let config = self.config.as_ref().unwrap_or(&usual);
        let face = self.face();
        let (wide, tall) = self.size(face);
        format!(
            r#"<main id="notch" class="{}" style="--accent:{};--card:{};--h:{}px;--w:{wide}px;--t:{tall}px">{}{}</main>"#,
            if self.open {
                "open"
            } else {
                match face {
                    Face::Alert => "alert",
                    Face::Level => "volume",
                    Face::Song => "news",
                    Face::Clock => "",
                    Face::Mini => "mini",
                    Face::Badge => "badge",
                    Face::Tucked => "tucked",
                }
            },
            color(&config.accent, &usual.accent),
            color(&config.card, &usual.card),
            self.height,
            self.pill(face),
            self.card(),
        )
    }

    // ---- Closed ----

    fn pill(&self, face: Face) -> String {
        let inside = match (face, self.alert(), self.playing()) {
            (Face::Alert, Some(n), _) => self.message(n),
            (Face::Level, ..) => self.volume_bar(),
            (Face::Song, _, Some(p)) => self.song(p),
            (Face::Mini, _, Some(p)) => self.mini(p),
            (Face::Badge, ..) => format!(r#"<div class="face" data-key="off">{}</div>"#, off()),
            _ => self.clock_face(),
        };
        format!(r#"<div class="pill">{inside}</div>"#)
    }

    /// The time, and beside it the date, the load or what plays.
    fn clock_face(&self) -> String {
        let playing = self.playing();
        let mut left = playing.map(small_cover).unwrap_or_default();
        let mut right = String::new();
        if self.config.as_ref().is_some_and(|c| c.beside == "load") {
            left += &format!("<small>CPU {}</small>", e(&self.cpu.say));
            right += &format!("<small>GPU {}</small>", e(&self.gpu.say));
        } else if playing.is_none() {
            let (day, date, _) = self.date();
            left += &format!("<small>{day} {date}</small>");
        }
        let time = if self.timer.end == 0.0 {
            format!("<b>{}</b>", self.clock(self.now))
        } else {
            format!(r#"<b class="left">{}</b>"#, self.countdown())
        };
        if self.muted() {
            right += &off();
        } else if playing.is_some() {
            right += BARS;
        }
        format!(
            r#"<div class="face" data-key="clock"><span>{left}</span>{time}<span>{right}</span></div>{}"#,
            self.dot()
        )
    }

    /// Small enough to stay over the title of a window.
    fn mini(&self, p: &Player) -> String {
        let mic = if self.muted() { off() } else { String::new() };
        format!(
            r#"<div class="face" data-key="mini">{}{mic}{}</div>{}"#,
            small_cover(p),
            BARS,
            self.dot()
        )
    }

    /// A song that just started.
    fn song(&self, p: &Player) -> String {
        format!(
            r#"<div class="face" data-key="{}">{}<span class="what"><b>{}</b><span>{}</span></span>{}</div>"#,
            e(&p.title),
            small_cover(p),
            e(&p.title),
            e(&p.author),
            BARS,
        )
    }

    fn volume_bar(&self) -> String {
        let (level, muted) = self.volume("pc").unwrap_or_default();
        let (class, icon) = if muted {
            ("level quiet", glyph::MUTED)
        } else {
            ("level", glyph::VOLUME)
        };
        let level = level.round();
        format!(
            r#"<div class="face {class}" data-key="volume"><i>{icon}</i><span class="track"><u style="width:{level}%"></u></span><b>{level}</b></div>"#
        )
    }

    /// A notification that just came.
    fn message(&self, n: &Note) -> String {
        let mut lines = n.lines();
        let (title, text) = if n.is_reminder() {
            (lines.next().unwrap_or_default(), n.app_name.clone())
        } else if self.show_text {
            let title = lines.next().unwrap_or(&n.app_name);
            (title, lines.collect::<Vec<_>>().join(" "))
        } else {
            (n.app_name.as_str(), "New notification".into())
        };
        let id = n.id.to_string();
        let close = format!("<i>{}</i>", glyph::CLOSE);
        format!(
            r#"<div class="face row" data-key="{id}"><button class="main" data-act="note" data-arg="{id}">{}<span class="what"><b>{}</b><span>{}</span></span></button>{}</div><div class="offers" data-key="o{id}">{}</div>"#,
            self.sender(n),
            e(title),
            e(&text),
            button("plain", "dismiss", &id, "Dismiss", &close),
            self.offers(n.id),
        )
    }

    /// The face of who wrote, or the icon of the app. Without the text it does not say who.
    fn sender(&self, n: &Note) -> String {
        if n.is_reminder() {
            return format!(r#"<span class="app"><i>{}</i></span>"#, glyph::BELL);
        }
        let picture = self.details.get(&n.id).and_then(|d| d.picture.as_deref());
        match picture
            .filter(|_| self.show_text)
            .and_then(|p| p.strip_prefix("file:///"))
        {
            Some(path) => {
                let path = path.replace("%20", " ").replace('/', "\\");
                format!(
                    r#"<span class="app face-of"><img src="{}" alt=""></span>"#,
                    asset(&path)
                )
            }
            None => self.app_icon(Some(&n.app_umid), &n.app_name),
        }
    }

    /// The field for a reply and the buttons of a notification.
    fn offers(&self, id: u32) -> String {
        let Some(d) = self.details.get(&id) else {
            return String::new();
        };
        let mut html = String::new();
        // Nobody should answer what they could not read.
        if !self.show_text {
            if d.input.is_some() {
                let show = chip(false, "show-text", "", "Show text to reply");
                html = format!(r#"<div class="chips">{show}</div>"#);
            }
            return html;
        }
        let send = d.buttons.iter().find(|b| b.sends);
        if let (Some(field), Some(send)) = (&d.input, send) {
            let (class, say) = if self.failed == id {
                ("chip failed", "Try again")
            } else {
                ("chip", send.name.as_str())
            };
            html += &format!(
                r#"<div class="reply"><input type="text" maxlength="2000" data-arg="{id}" placeholder="{h}" aria-label="{h}"><button class="{class}" data-act="send">{}</button></div>"#,
                e(say),
                h = e(&field.hint),
            );
        }
        let mut chips = String::new();
        for (i, b) in d.buttons.iter().enumerate().filter(|(_, b)| !b.sends) {
            chips += &chip(false, "press", &format!("{id} {i}"), &b.name);
        }
        if !chips.is_empty() {
            html += &format!(r#"<div class="chips">{chips}</div>"#);
        }
        html
    }

    /// Always there, so it can grow and shrink.
    fn dot(&self) -> &'static str {
        if self.unseen() {
            r#"<span class="dot on"></span>"#
        } else {
            r#"<span class="dot"></span>"#
        }
    }

    fn clock(&self, at: f64) -> String {
        let minutes = (self.local(at) / MINUTE) as i64;
        let (hour, minute) = (minutes / 60 % 24, minutes % 60);
        if !self.half_day {
            return format!("{hour:02}:{minute:02}");
        }
        let half = if hour < 12 { "AM" } else { "PM" };
        format!("{}:{minute:02} {half}", (hour + 11) % 12 + 1)
    }

    /// "Thu", 31, "Dec"
    fn date(&self) -> (&'static str, i64, &'static str) {
        let today = self.today();
        let (_, month, date) = calendar::date(today);
        let day = DAYS[calendar::weekday(today)];
        (&day[..3], date, &MONTHS[month][..3])
    }

    fn ago(&self, then: i64) -> String {
        let minutes = ((self.now - then as f64) / MINUTE).max(0.0) as i64;
        match minutes {
            0 => "now".into(),
            1..60 => format!("{minutes}m"),
            60..1440 => format!("{}h", minutes / 60),
            _ => format!("{}d", minutes / 1440),
        }
    }

    // ---- Open ----

    fn card(&self) -> String {
        let mut tabs = String::new();
        let mut title = "";
        for (tab, name) in TABS {
            let on = tab == self.tab;
            if on {
                title = name;
            }
            let icon = match tab {
                Tab::Music => glyph::MUSIC,
                Tab::Notifications => glyph::BELL,
                Tab::Controls => glyph::CONTROLS,
                Tab::Mixer => glyph::VOLUME,
                Tab::System => glyph::SYSTEM,
                Tab::Tray => glyph::GRID,
                Tab::Clipboard => glyph::CLIPBOARD,
                Tab::Capture => glyph::RECORD,
                Tab::Timer | Tab::Calendar => glyph::CLOCK,
                Tab::Keys => glyph::KEYS,
            };
            let dot = if tab == Tab::Notifications {
                self.dot()
            } else {
                ""
            };
            let class = if on { "tab on" } else { "tab" };
            let inside = format!("<i>{icon}</i>{dot}");
            let hint = self.hint(&format!("tab {name}"), name);
            tabs += &button(class, "tab", name, &hint, &inside);
        }
        let gear = format!("<i>{}</i>", glyph::SETTINGS);
        let gear = button("tab", "popup", "settings", "Settings", &gear);
        let body = match self.tab {
            Tab::Music => self.music(),
            Tab::Notifications => self.notifications(),
            Tab::Controls => self.controls(),
            Tab::Mixer => self.mixer(),
            Tab::System => self.system(),
            Tab::Tray => self.tray(),
            Tab::Clipboard => self.clipboard(),
            Tab::Capture => self.capture(),
            Tab::Timer => self.timers(),
            Tab::Keys => self.shortcuts(),
            Tab::Calendar => self.calendar(),
        };
        let (mut nav, mut day_on) = ("", "");
        if self.tab == Tab::Calendar {
            (title, nav, day_on) = ("Calendar", "away", " on");
        }
        // Who reads the clock with AM and PM, reads the month first.
        let (day, date, month) = self.date();
        let date = if self.half_day {
            format!("{day}, {month} {date}")
        } else {
            format!("{day} {date} {month}")
        };
        let class = format!("day{day_on}");
        let hint = self.hint("calendar", "Calendar");
        let date = button(&class, "calendar", "", &hint, &date);
        let now = format!("<b>{}</b>{date}", self.clock(self.now));
        // A different `data-key` makes the page swap the section instead of changing it.
        format!(
            r#"<div class="card"><header><h1>{title}</h1><nav class="{nav}" style="--at:{}">{tabs}</nav><time>{now}</time>{gear}</header><section class="{}" data-key="{title}" style="--from:{}px">{body}</section></div>"#,
            self.tab as usize,
            title.to_lowercase(),
            if self.back { -22 } else { 22 },
        )
    }

    fn app_icon(&self, app: Option<&str>, name: &str) -> String {
        match app.and_then(|app| self.icons.find(app)) {
            Some(url) => format!(r#"<span class="app"><img src="{url}" alt=""></span>"#),
            None => {
                let first = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
                let first = first.to_uppercase().to_string();
                format!(r#"<span class="app letter">{}</span>"#, e(&first))
            }
        }
    }

    /// The speaker and slider of a volume control.
    fn volume_control(&self, key: &str, name: &str) -> String {
        let Some((level, muted)) = self.volume(key) else {
            return String::new();
        };
        let (icon, hint) = if muted {
            (glyph::MUTED, format!("Unmute {name}"))
        } else {
            (glyph::VOLUME, format!("Mute {name}"))
        };
        let class = if muted { "plain muted" } else { "plain" };
        let mute = button(class, "mute", key, &hint, &format!("<i>{icon}</i>"));
        mute + &slider("volume", key, &format!("Volume of {name}"), level)
    }

    fn music(&self) -> String {
        let Some(p) = self.player() else {
            let nothing = empty(
                glyph::MUSIC,
                "Nothing is playing",
                "Start a song or a video and it shows up here.",
            );
            let volume = self.volume_control("pc", "this PC");
            return format!(r#"{nothing}<div class="deck">{volume}</div>"#);
        };
        let c = &p.available_controls;
        let key = |on: bool, class: &str, act: &str, name: &str, icon: char| {
            let off = if on { "" } else { " disabled" };
            format!(
                r#"<button class="{class}" data-act="{act}" data-tip="{name}" aria-label="{name}"{off}><i>{icon}</i></button>"#
            )
        };
        let (play, icon) = if p.playing {
            ("Pause", glyph::PAUSE)
        } else {
            ("Play", glyph::PLAY)
        };
        let can_play = c.toggle_play_pause || c.play || c.pause;
        let art = match cover(p) {
            Some(img) => format!(r#"<div class="art"><div class="glow">{img}</div>{img}</div>"#),
            None => format!(r#"<div class="art none"><i>{}</i></div>"#, glyph::MUSIC),
        };
        let source = if self.players.len() > 1 {
            button(
                "source",
                "source",
                "",
                "Show the next player",
                &e(&p.owner.name),
            )
        } else {
            format!(r#"<span class="source">{}</span>"#, e(&p.owner.name))
        };
        let own = !self.volumes("player").is_empty();
        let name = if own {
            p.owner.name.as_str()
        } else {
            "this PC"
        };
        let title = if p.title.is_empty() {
            "Untitled"
        } else {
            &p.title
        };
        let time = p.length().map(|length| {
            let here = p.position(self.now) / SECOND;
            let here = self.seeking.unwrap_or(here).floor();
            let end = (length / SECOND).floor();
            let off = if c.seek { "" } else { " disabled" };
            format!(
                r#"<div class="time"><span>{}</span><input type="range" min="0" max="{end}" data-act="seek" aria-label="Position" value="{here}"{off}><span>{}</span></div>"#,
                span(here),
                span(end),
            )
        });
        let time = time.unwrap_or_default();
        format!(
            r#"{art}<div class="song">{source}<h2>{}</h2><p>{}</p><div class="deck">{}{}{}{}</div></div>{time}"#,
            e(title),
            e(&p.author),
            key(c.previous, "round", "previous", "Previous", glyph::PREVIOUS),
            key(can_play, "round play", "play", play, icon),
            key(c.next, "round", "next", "Next", glyph::NEXT),
            self.volume_control("player", name),
        )
    }

    fn notifications(&self) -> String {
        let count = self.notes.len();
        let plural = if count == 1 { "" } else { "s" };
        let (text, mode) = if self.show_text {
            ("Hide text", "text")
        } else {
            ("Show text", "apps")
        };
        let mut html = format!(
            r#"<div class="bar"><span>{count} notification{plural}</span>{}{}{}</div><ul class="list" data-key="{mode}">"#,
            chip(false, "show-text", "", text),
            chip(self.on("quiet"), "quiet", "", "Do not disturb"),
            chip(false, "clear-notes", "", "Clear all"),
        );
        if self.show_text {
            for n in self.notes.iter().take(ROWS) {
                let mut lines = n.lines();
                let title = lines.next().unwrap_or_default();
                let rest = lines.collect::<Vec<_>>().join(" ");
                html += &self.note(n, title, &rest, &n.id.to_string());
            }
        } else {
            // Without the text, one row per app says as much as forty.
            let mut apps: Vec<(&Note, usize)> = Vec::new();
            for n in &self.notes {
                // The user wrote these, there is nothing to hide.
                if n.is_reminder() {
                    let text = n.lines().next().unwrap_or_default();
                    html += &self.note(n, text, "", &n.id.to_string());
                    continue;
                }
                match apps.iter_mut().find(|(a, _)| a.app_umid == n.app_umid) {
                    Some((_, count)) => *count += 1,
                    None => apps.push((n, 1)),
                }
            }
            for (n, count) in apps {
                let plural = if count == 1 { "" } else { "s" };
                let title = format!("{count} notification{plural}");
                html += &self.note(n, &title, "", &n.app_umid);
            }
        }
        html += "</ul>";
        if count == 0 {
            html += &empty(
                glyph::BELL,
                "All caught up",
                "New notifications show up here.",
            );
        }
        html
    }

    /// `key` is what the row stands for: one notification, or all of an app.
    fn note(&self, n: &Note, title: &str, text: &str, key: &str) -> String {
        let text = if text.is_empty() {
            String::new()
        } else {
            format!("<span>{}</span>", e(text))
        };
        let close = format!("<i>{}</i>", glyph::CLOSE);
        let one = key == n.id.to_string();
        let sender = if one {
            self.sender(n)
        } else {
            self.app_icon(Some(&n.app_umid), &n.app_name)
        };
        let mut answer = String::new();
        let mut offers = String::new();
        if one && self.details.get(&n.id).is_some_and(|d| d.input.is_some()) {
            let icon = format!("<i>{}</i>", glyph::REPLY);
            answer = button("plain", "answer", key, "Reply", &icon);
            if self.replying == n.id {
                offers = format!(r#"<div class="offers">{}</div>"#, self.offers(n.id));
            }
        }
        format!(
            r#"<li class="row" data-key="{}"><button class="main" data-act="note" data-arg="{}">{sender}<span class="what"><small>{}</small><b>{}</b>{text}</span></button>{answer}<span class="end"><time>{}</time>{}</span>{offers}</li>"#,
            e(key),
            n.id,
            e(&n.app_name),
            e(title),
            self.ago(n.date),
            button("plain", "dismiss", key, "Dismiss", &close),
        )
    }

    fn controls(&self) -> String {
        let slab = |icon: char, name: &str, value: f64, input: String| {
            let value = value.round();
            format!(
                r#"<label class="slab"><i>{icon}</i><b>{name}</b><em>{value}%</em>{input}</label>"#
            )
        };
        let mut html = String::from(r#"<div class="slabs">"#);
        if let Some(b) = self.screen().and_then(|m| m.brightness) {
            let b = self.held("brightness", b);
            let input = slider("brightness", "", "Brightness", b);
            html += &slab(glyph::BRIGHTNESS, "Brightness", b, input);
        }
        if let Some((level, muted)) = self.volume("pc") {
            let icon = if muted { glyph::MUTED } else { glyph::VOLUME };
            let input = slider("volume", "pc", "Volume", level);
            html += &slab(icon, "Volume", level, input);
        }
        html += r#"</div><div class="toggles">"#;

        let mut toggle = |on: bool, class: &str, icon: char, name: &str, say: &str, act: &str| {
            let keys = if act == "night" && !self.helper {
                format!(r#" data-tip="{}""#, e(NO_HELPER))
            } else {
                self.tip_of(act)
            };
            let (act, arg) = act.split_once(' ').unwrap_or((act, ""));
            let on = if on { " on" } else { "" };
            let _ = write!(
                html,
                r#"<button class="toggle {class}{on}" data-act="{act}" data-arg="{arg}"{keys}><i>{icon}</i><b>{name}</b><small>{say}</small></button>"#
            );
        };
        let state = |on: bool| if on { "On" } else { "Off" };
        let mut switch = |class: &str, icon: char, name: &str, act: &str| {
            let on = self.on(act);
            // Only the helper can switch night light.
            let say = if act == "night" && !self.helper {
                "Unavailable"
            } else {
                state(on)
            };
            toggle(on, class, icon, name, say, act);
        };
        for r in &self.radios {
            match r.kind.as_str() {
                "WiFi" => switch("wifi", glyph::WIFI, "Wi-Fi", "radio WiFi"),
                "Bluetooth" => switch(
                    "bluetooth",
                    glyph::BLUETOOTH,
                    "Bluetooth",
                    "radio Bluetooth",
                ),
                _ => {}
            }
        }
        switch("night", glyph::NIGHT, "Night light", "night");
        switch("", glyph::QUIET, "Do not disturb", "quiet");
        if self.microphone().is_some() {
            let muted = self.muted();
            let (icon, say) = if muted {
                (glyph::MIC_OFF, "Muted")
            } else {
                (glyph::MIC, "Live")
            };
            toggle(muted, "mic", icon, "Mic", say, "microphone");
        }

        let mut more = String::new();
        for (class, act, arg, icon, name) in [
            ("", "dark", "", glyph::MOON, "Dark mode"),
            ("", "popup", "wifi", glyph::WIFI, "Networks"),
            ("", "popup", "bluetooth", glyph::BLUETOOTH, "Devices"),
            ("", "lock", "", glyph::LOCK, "Lock"),
            ("", "popup", "power", glyph::POWER, "Power"),
        ] {
            let on = if act == "dark" && self.on("dark") {
                "on"
            } else {
                class
            };
            let keys = self.tip_of(act);
            let _ = write!(
                more,
                r#"<button class="{on}" data-act="{act}" data-arg="{arg}"{keys}><i>{icon}</i>{name}</button>"#
            );
        }
        format!(r#"{html}</div><div class="more">{more}</div>"#)
    }

    fn mixer(&self) -> String {
        let mut html = String::from(r#"<h3>Play through</h3><div class="chips">"#);
        for d in &self.outputs {
            let on = d.is_default_multimedia;
            html += &chip(on, "output", &d.id, device_name(&d.name));
        }
        html += r#"</div><h3>Apps</h3><ul class="list">"#;
        for row in mixer(&self.outputs) {
            let key = row.key();
            let (level, muted) = self.volume(&key).unwrap_or((0.0, row.muted));
            let elsewhere = self
                .outputs
                .iter()
                .find(|d| d.id == row.device && !d.is_default_multimedia)
                .map(|d| format!("<small>{}</small>", e(device_name(&d.name))))
                .unwrap_or_default();
            let say = if muted {
                "Muted".into()
            } else {
                format!("{}%", level.round())
            };
            let _ = write!(
                html,
                r#"<li class="row{}" data-key="{}">{}<span class="what"><b>{}</b>{elsewhere}</span><em>{say}</em>{}</li>"#,
                if muted { " off" } else { "" },
                e(&key),
                self.app_icon(row.path.as_deref(), &row.name),
                e(&row.name),
                self.volume_control(&key, &row.name),
            );
        }
        html + "</ul>"
    }

    fn system(&self) -> String {
        let mut html = format!(r#"<div class="meters" style="--pace:{}s">"#, self.pace);
        for (name, icon, meter) in [
            ("CPU", glyph::CPU, &self.cpu),
            ("GPU", glyph::GPU, &self.gpu),
            ("Memory", glyph::MEMORY, &self.memory),
            ("Network", glyph::NETWORK, &self.network),
        ] {
            // The network has no 100%, so its line is measured against its own peak.
            let full = if name == "Network" {
                meter.past.iter().copied().fold(125_000.0, f64::max)
            } else {
                100.0
            };
            // The newest is still outside. It slides in until the next one comes.
            let step = 100.0 / Meter::SPAN as f64;
            let first = 100.0 + step * (2.0 - meter.past.len() as f64);
            let mut line = String::new();
            for (i, value) in meter.past.iter().enumerate() {
                let x = first + step * i as f64;
                let y = 29.0 - (value / full).clamp(0.0, 1.0) * 27.0;
                let _ = write!(line, "{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" });
            }
            let area = if line.is_empty() {
                String::new()
            } else {
                format!("{line}V30H{first:.1}Z")
            };
            let _ = write!(
                html,
                r#"<div class="meter"><i>{icon}</i><small>{name}</small><em>{}</em><b>{}</b><span>{}</span><svg viewBox="0 0 100 30" preserveAspectRatio="none"><g data-key="{}"><path class="area" d="{area}"></path><path d="{line}"></path></g></svg></div>"#,
                e(&meter.extra),
                e(&meter.say),
                e(&meter.detail),
                meter.count,
            );
        }
        html + "</div>"
    }

    fn tray(&self) -> String {
        let mut html = String::from(r#"<div class="grid">"#);
        for t in self.tray.iter().filter(|t| t.shown()) {
            let picture = match &t.icon_path {
                Some(path) => {
                    let hash = t.icon_image_hash.as_deref().unwrap_or_default();
                    // The file keeps its name when the icon changes.
                    let url = format!("{}?{}", asset(path), e(hash));
                    if t.is_glyph {
                        format!(r#"<span class="glyph" style="--icon:url('{url}')"></span>"#)
                    } else {
                        format!(r#"<img src="{url}" alt="">"#)
                    }
                }
                None => format!("<i>{}</i>", glyph::GRID),
            };
            let _ = write!(
                html,
                r#"<button data-act="tray" data-arg="{}" data-tip="{}">{picture}<span>{}</span></button>"#,
                e(&t.session_id),
                e(&t.tooltip),
                e(t.label()),
            );
        }
        html + "</div>"
    }

    fn clipboard(&self) -> String {
        if !self.keep_copies {
            let off = empty(
                glyph::CLIPBOARD,
                "Your copies are not kept",
                "Seelen saves everything you copy, passwords too. The notch erases it for you until you turn this on.",
            );
            let on = chip(true, "keep-copies", "", "Keep my copies");
            return format!(r#"{off}<div class="center">{on}</div>"#);
        }
        let mut html = String::from(r#"<div class="bar"><div class="chips">"#);
        for (name, kind) in KINDS {
            html += &chip(self.kind == kind, "kind", name, name);
        }
        html += "</div><span></span>";
        html += &chip(false, "clear-copies", "", "Clear");
        html += &chip(false, "keep-copies", "", "Turn off");
        html += "</div>";

        let wanted = |c: &&Clip| self.kind.is_none_or(|k| c.content.kind() == k);
        let rows: Vec<_> = self.copies.history.iter().filter(wanted).collect();
        let none = rows.is_empty();
        let _ = write!(html, r#"<ul class="list" data-key="{:?}">"#, self.kind);
        for c in rows.into_iter().take(ROWS) {
            let (icon, text) = match c.content.kind() {
                Kind::Text => (glyph::COPY, None),
                Kind::Link => (glyph::LINK, c.content.web_link.clone()),
                Kind::Picture => (glyph::PICTURE, Some("Picture".into())),
                Kind::Files => {
                    let files = c.content.files.as_deref().unwrap_or_default();
                    let names: Vec<_> = files
                        .iter()
                        .map(|f| f.rsplit('\\').next().unwrap_or(f))
                        .collect();
                    (glyph::FOLDER, Some(names.join(", ")))
                }
            };
            let text = text.or_else(|| c.content.text.clone()).unwrap_or_default();
            // One line is shown, a copied book should not become a page.
            let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let line: String = line.chars().take(120).collect();
            let id = e(&c.id);
            let copied = self.copied.0 == c.id && self.now < self.copied.1;
            let pinned = self.copies.pinned_ids.contains(&c.id);
            let (pin, hint) = if pinned {
                (glyph::PINNED, "Unpin")
            } else {
                (glyph::PIN, "Pin")
            };
            let time = if copied {
                "Copied".into()
            } else {
                self.ago(c.timestamp)
            };
            // The page made a small one of it, and shows the whole picture under the pointer.
            let mark = match (c.content.kind(), &c.content.bitmap) {
                (Kind::Picture, Some(small)) if small.starts_with("blob:") => {
                    format!(r#"<img class="shot" src="{}" alt="">"#, e(small))
                }
                _ => format!("<i>{icon}</i>"),
            };
            let _ = write!(
                html,
                r#"<li class="row" data-key="{id}"><button class="main" data-act="copy" data-arg="{id}" data-tip="Copy again"><span class="app">{mark}</span><span class="what"><b>{}</b></span></button><span class="end"><time>{time}</time>{}</span>{}</li>"#,
                e(&line),
                button(
                    "plain",
                    "forget",
                    &c.id,
                    "Delete",
                    &format!("<i>{}</i>", glyph::CLOSE),
                ),
                button(
                    if pinned { "plain on" } else { "plain" },
                    "pin",
                    &c.id,
                    hint,
                    &format!("<i>{pin}</i>"),
                ),
            );
        }
        html += "</ul>";
        if none {
            html += &empty(
                glyph::CLIPBOARD,
                "Nothing here yet",
                "What you copy next shows up here.",
            );
        }
        html
    }

    fn capture(&self) -> String {
        let mut html = String::from(r#"<div class="pair">"#);
        for (act, icon, name, text) in [
            (
                "screenshot",
                glyph::SNIP,
                "Screenshot",
                "Drag over what you want",
            ),
            (
                "record",
                glyph::RECORD,
                "Screen recording",
                "Pick an area, then start",
            ),
        ] {
            let keys = e(&self.keys_of(act).unwrap_or_default());
            let _ = write!(
                html,
                r#"<button class="{act}" data-act="{act}"><i>{icon}</i><b>{name}</b><small>{text}</small><kbd>{keys}</kbd></button>"#
            );
        }
        let pictures = chip(false, "folder", "screenshots", "Screenshot folder");
        let videos = chip(false, "folder", "recordings", "Recording folder");
        html + &format!(
            r#"</div><div class="bar hint"><span>Snipping Tool saves both. Choose where:</span>{pictures}{videos}</div>"#,
        )
    }

    fn calendar(&self) -> String {
        let first = calendar::first_of(self.month);
        let (year, month, _) = calendar::date(first);
        let arrow = |by: &str, name: &str, icon: char| {
            button("plain", "month", by, name, &format!("<i>{icon}</i>"))
        };
        let mut html = format!(
            r#"<div class="month"><div class="bar"><b>{} {year}</b>{}{}{}</div><div class="days">"#,
            MONTHS[month],
            chip(false, "calendar", "", "Today"),
            arrow("-1", "Previous month", glyph::LEFT),
            arrow("1", "Next month", glyph::RIGHT),
        );
        // Who reads the month first, also starts the week on Sunday.
        let start = if self.half_day { 0 } else { 1 };
        for i in start..start + 7 {
            let _ = write!(html, "<small>{}</small>", &DAYS[i % 7][..2]);
        }
        let before = (calendar::weekday(first) + 7 - start) % 7;
        // Always six weeks, so the card keeps its height.
        for day in (first - before as i64..).take(42) {
            let (_, its_month, date) = calendar::date(day);
            let mut class = String::new();
            for (is, name) in [
                (its_month != month, "out "),
                (day == self.today(), "today "),
                (day == self.day, "on"),
            ] {
                class += if is { name } else { "" };
            }
            let dot = if self.reminders.iter().any(|r| r.day == day) {
                "<u></u>"
            } else {
                ""
            };
            let _ = write!(
                html,
                r#"<button class="{class}" data-act="day" data-arg="{day}" aria-label="{}">{date}{dot}</button>"#,
                self.day_name(day),
            );
        }

        let hint = if self.half_day {
            "3pm Dentist"
        } else {
            "15:00 Dentist"
        };
        let _ = write!(
            html,
            r#"</div></div><div class="agenda"><h2>{}</h2><div class="reply"><input type="text" maxlength="200" data-send="remind" data-arg="{}" placeholder="{hint}" aria-label="New note or reminder"><button class="chip" data-act="send">Add</button></div>"#,
            self.day_name(self.day),
            self.day,
        );
        let mut rows: Vec<_> = self.reminders.iter().collect();
        rows.retain(|r| r.day == self.day);
        rows.sort_by_key(|r| r.minute);
        if rows.is_empty() {
            return html
                + "<p>Write a note for this day. Start it with a time and the notch reminds you.</p></div>";
        }
        let _ = write!(html, r#"<ul class="list" data-key="{}">"#, self.day);
        for r in rows {
            let id = r.id.to_string();
            let time = r.at(self.zone).map(|at| self.clock(at));
            let _ = write!(
                html,
                r#"<li class="row" data-key="{id}"><span class="what"><small>{}</small><b>{}</b></span>{}</li>"#,
                time.as_deref().unwrap_or("Note"),
                e(&r.text),
                button(
                    "plain",
                    "forget-reminder",
                    &id,
                    "Delete",
                    &format!("<i>{}</i>", glyph::CLOSE),
                ),
            );
        }
        html + "</ul></div>"
    }

    /// "Friday, January 1" or "Friday 1 January"
    fn day_name(&self, day: i64) -> String {
        let (_, month, date) = calendar::date(day);
        let (name, month) = (DAYS[calendar::weekday(day)], MONTHS[month]);
        if self.half_day {
            format!("{name}, {month} {date}")
        } else {
            format!("{name} {date} {month}")
        }
    }

    /// A name with its keys below, for a tooltip.
    fn hint(&self, action: &str, name: &str) -> String {
        match self.keys_of(action) {
            Some(keys) => format!("{name}\n{keys}"),
            None => name.into(),
        }
    }

    /// The keys alone, for what says its name already.
    fn tip_of(&self, action: &str) -> String {
        let keys = self.keys_of(action);
        keys.map(|k| format!(r#" data-tip="{}""#, e(&k)))
            .unwrap_or_default()
    }

    fn shortcuts(&self) -> String {
        let mut html = String::from(r#"<ul class="list pairs">"#);
        for (action, name, windows) in keys::ACTIONS {
            let own = self.shortcuts.get(action).map(|s| s.say());
            let (class, tip) = if self.taken.contains(action) {
                (
                    "keys taken",
                    r#" data-tip="Another program has these keys""#,
                )
            } else {
                ("keys", "")
            };
            let none = if windows.is_empty() { "None" } else { windows };
            let _ = write!(
                html,
                r#"<li class="row" data-key="{action}"><b>{name}</b><input type="text" class="{class}" readonly data-catch="{action}" value="{}" placeholder="{none}" aria-label="Shortcut: {name}"{tip}></li>"#,
                e(&own.unwrap_or_default()),
            );
        }
        let hint = if self.helper {
            "Click a field and press the keys. Backspace clears it. The gray ones are Windows' own and always work."
        } else {
            NO_HELPER
        };
        html + &format!(r#"</ul><p class="hint">{hint}</p>"#)
    }

    fn countdown(&self) -> String {
        let left = self.timer.left(self.now);
        if left <= 0.0 {
            return "Time's up".into();
        }
        span((left / SECOND).ceil())
    }

    fn timers(&self) -> String {
        let mut html = String::from(r#"<h3>Quick timer</h3><div class="chips">"#);
        for (minutes, name) in [
            ("5", "5 min"),
            ("10", "10 min"),
            ("15", "15 min"),
            ("30", "30 min"),
            ("60", "1 hour"),
        ] {
            html += &chip(false, "start-timer", minutes, name);
        }
        html += "</div>";
        if self.timer.end == 0.0 {
            return html;
        }
        let left = self.timer.left(self.now);
        let part = 100.0 - left / self.timer.total.max(1.0) * 100.0;
        let (say, pause) = if left <= 0.0 {
            ("Finished".into(), None)
        } else if self.timer.running() {
            let end = self.clock(self.timer.end);
            (format!("Ends at {end}"), Some(("Pause", glyph::PAUSE)))
        } else {
            ("Paused".into(), Some(("Resume", glyph::PLAY)))
        };
        let pause = pause
            .map(|(name, icon)| button("round", "pause-timer", "", name, &format!("<i>{icon}</i>")))
            .unwrap_or_default();
        let stop = format!("<i>{}</i>", glyph::CLOSE);
        let stop = button("round", "stop-timer", "", "Stop", &stop);
        html + &format!(
            r#"<div class="countdown" style="--v:{part:.1}%"><b>{}</b><span>{say}</span>{pause}{stop}</div>"#,
            self.countdown(),
        )
    }
}
