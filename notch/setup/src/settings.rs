//! What changes in Seelen's settings, and how it goes back.

use serde_json::{Map, Value, json};

const NOTCH: &str = "@winloaf/notch";
const BAR: &str = "@seelen/fancy-toolbar";
const FLYOUTS: &str = "@seelen/flyouts";
const WIDGETS: &str = "byWidget";
const PACE: &str = "pollingInterval";

/// BradfordLH's own look. Who has the notch already keeps theirs.
fn look() -> Value {
    json!({ "accent": "#6644dd", "card": "#0f0f0c", "beside": "load" })
}

/// Turns the notch on, and says what was there before.
pub fn turn_on(settings: &mut Value) -> Value {
    let before = json!({
        WIDGETS: {
            NOTCH: settings[WIDGETS][NOTCH],
            BAR: settings[WIDGETS][BAR],
            FLYOUTS: settings[WIDGETS][FLYOUTS],
        },
        PACE: settings[PACE],
    });
    // Seconds between two readings for the System tab.
    if settings[PACE].is_null() {
        settings[PACE] = json!(3);
    }
    let widgets = &mut settings[WIDGETS];
    if widgets[NOTCH].is_null() {
        widgets[NOTCH] = look();
    }
    widgets[NOTCH]["enabled"] = json!(true);
    widgets[BAR]["enabled"] = json!(false);
    for what in [
        "showVolumeChange",
        "showBrightnessChange",
        "showMediaPlayerChange",
        "showNotifications",
    ] {
        widgets[FLYOUTS][what] = json!(false);
    }
    before
}

/// Puts back what `turn_on` found.
pub fn put_back(settings: &mut Value, before: &Value) {
    let put = |place: &mut Map<String, Value>, old: &Map<String, Value>| {
        for (name, value) in old.iter().filter(|(name, _)| *name != WIDGETS) {
            if value.is_null() {
                place.remove(name);
            } else {
                place.insert(name.clone(), value.clone());
            }
        }
    };
    if let (Some(all), Some(old)) = (settings.as_object_mut(), before.as_object()) {
        put(all, old);
    }
    if let (Some(widgets), Some(old)) = (
        settings[WIDGETS].as_object_mut(),
        before[WIDGETS].as_object(),
    ) {
        put(widgets, old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_there_comes_back() {
        let old = json!({
            "language": "en",
            PACE: 10,
            WIDGETS: { BAR: { "enabled": true, "margin": 4 }, "@seelen/weg": { "enabled": true } },
        });
        let mut new = old.clone();
        let before = turn_on(&mut new);
        assert_eq!(new[WIDGETS][NOTCH]["accent"], "#6644dd");
        assert_eq!(new[WIDGETS][NOTCH]["enabled"], true);
        assert_eq!(new[WIDGETS][BAR], json!({ "enabled": false, "margin": 4 }));
        assert_eq!(new[WIDGETS][FLYOUTS]["showNotifications"], false);
        assert_eq!((&new[PACE], &new["language"]), (&json!(10), &json!("en")));
        put_back(&mut new, &before);
        assert_eq!(new, old);
    }

    #[test]
    fn a_new_seelen_starts_with_the_notch_and_an_own_look_stays() {
        let mut new = json!({});
        turn_on(&mut new);
        assert_eq!(
            (&new[PACE], &new[WIDGETS][BAR]["enabled"]),
            (&json!(3), &json!(false))
        );
        new[WIDGETS][NOTCH]["accent"] = json!("#ff0000");
        turn_on(&mut new);
        assert_eq!(new[WIDGETS][NOTCH]["accent"], "#ff0000");
    }
}
