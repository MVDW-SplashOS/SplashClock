//! The clock on the desktop. SplashShell draws it with data/live/main.rhai,
//! also when Clock does not run; that script cannot read files, so what it
//! needs to know is written for it here: the faces and the second hand chosen
//! in Settings, the cities with the coming changes of their clocks, and the alarms.

use crate::model::{self, Store};
use crate::APP_ID;
use gtk::{gio, gio::prelude::*, glib};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const DECLARED: &str = include_str!("../data/settings/com.splashos.Clock.json");
/// The script has a limit; a longer name does not fit on it anyway.
const NAME: usize = 60;
const MOST: usize = 10;

fn data_file() -> PathBuf {
    glib::user_data_dir().join("splashos/live").join(APP_ID).join("data.json")
}

fn chosen_file() -> PathBuf {
    glib::user_config_dir().join(format!("splashos/settings/{APP_ID}.json"))
}

/// Write what the widget shows, if that changed.
pub fn update(store: &Store, h24: bool) {
    let path = data_file();
    let chosen = chosen(&chosen_file());
    let text = data(store, h24, &faces(&chosen), smooth(&chosen), glib::real_time() / 1_000_000).to_string();
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return;
    }
    let dir = path.parent().expect("a folder");
    // through a temporary file: the shell never sees half of it
    if let Err(e) = std::fs::create_dir_all(dir).map_err(|e| e.to_string()).and_then(|_| glib::file_set_contents(&path, text.as_bytes()).map_err(|e| e.to_string())) {
        eprintln!("splash-clock: cannot write {}: {e}", path.display());
    }
}

/// Calls `f` when Settings changes something, for as long as the monitor lives.
pub fn watch(f: impl Fn() + 'static) -> Option<gio::FileMonitor> {
    let path = chosen_file();
    // a folder that is not there cannot be watched
    let _ = std::fs::create_dir_all(path.parent()?);
    let m = gio::File::for_path(&path).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE).ok()?;
    m.connect_changed(move |_, _, _, _| f());
    Some(m)
}

/// Our page in Settings, where the faces are chosen.
pub fn settings(app: &adw::Application) {
    let Some(bus) = app.dbus_connection() else { return };
    let args = ("show-panel", vec![format!("app/{APP_ID}").to_variant()], std::collections::HashMap::<String, glib::Variant>::new()).to_variant();
    bus.call(Some("com.splashos.Settings"), "/com/splashos/Settings", "org.freedesktop.Application", "ActivateAction", Some(&args), None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |r| {
        if let Err(e) = r {
            eprintln!("splash-clock: Settings: {e}");
        }
    });
}

/// What the user chose in Settings; null without (usable) choices.
fn chosen(path: &Path) -> Value {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Does the second hand glide? It ticks unless that was chosen.
fn smooth(chosen: &Value) -> bool {
    chosen["second-hand"] == "smooth"
}

/// The face of each size: the user's choice, else the declared one.
fn faces(chosen: &Value) -> Map<String, Value> {
    let declared: Value = serde_json::from_str(DECLARED).expect("our own settings");
    let settings = declared["groups"].as_array().into_iter().flatten().flat_map(|g| g["settings"].as_array().into_iter().flatten());
    settings
        .filter_map(|s| {
            let key = s["key"].as_str()?;
            let known = s["choices"].as_array()?.iter().any(|c| c["value"] == chosen[key]);
            Some((key.strip_prefix("face-")?.to_string(), if known { chosen[key].clone() } else { s["default"].clone() }))
        })
        .collect()
}

fn data(store: &Store, h24: bool, faces: &Map<String, Value>, smooth: bool, now: i64) -> Value {
    let short = |s: &str| s.chars().take(NAME).collect::<String>();
    let worlds: Vec<Value> = store
        .worlds
        .iter()
        .filter_map(|name| Some(json!({ "name": short(&model::city_name(name)), "offsets": offsets(&model::zone(name)?, now) })))
        .take(MOST)
        .collect();
    let mut alarms: Vec<_> = store.alarms.iter().filter_map(|a| Some((a.next.filter(|n| *n > now)?, a))).collect();
    alarms.sort_by_key(|(at, _)| *at);
    let alarms: Vec<Value> = alarms
        .into_iter()
        .take(MOST)
        .map(|(at, a)| {
            // the ring itself: a snoozed alarm is later than its own time
            let time = glib::DateTime::from_unix_local(at).map(|t| model::clock(&t, h24)).unwrap_or_default();
            json!({ "at": at, "time": time, "name": if a.name.is_empty() { "Alarm".into() } else { short(&a.name) } })
        })
        .collect();
    json!({ "h24": h24, "faces": faces, "smooth": smooth, "worlds": worlds, "alarms": alarms })
}

/// Seconds from UTC, and from when: now, and after each change of the clocks
/// in a bit more than a year, so the widget stays right on its own.
fn offsets(zone: &glib::TimeZone, now: i64) -> Vec<(i64, i32)> {
    const DAY: i64 = 86400;
    let at = |t: i64| zone.offset(zone.find_interval(glib::TimeType::Universal, t));
    let mut out = vec![(0, at(now))];
    // from midnight: the same answer all day
    let start = now / DAY * DAY;
    for day in 0..400 {
        let (mut before, mut after) = ((start + day * DAY).max(now), start + (day + 1) * DAY);
        let new = at(after);
        if at(before) == new {
            continue;
        }
        while after - before > 1 {
            let middle = (before + after) / 2;
            if at(middle) == new { after = middle } else { before = middle }
        }
        out.push((after, new));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Alarm;

    // 2026-12-12 12:00 UTC
    const NOW: i64 = 1_797_076_800;

    #[test]
    fn clocks_that_change() {
        let of = |z: &str| offsets(&model::zone(z).unwrap(), NOW);
        assert_eq!(of("Asia/Tokyo"), [(0, 32400)]);
        // 28 March and 31 October 2027, 1:00 UTC
        assert_eq!(of("Europe/Amsterdam"), [(0, 3600), (1_806_195_600, 7200), (1_824_944_400, 3600)]);
        // the same just before the change, and none left behind after it
        assert_eq!(offsets(&model::zone("Europe/Amsterdam").unwrap(), 1_806_195_599)[..2], [(0, 3600), (1_806_195_600, 7200)]);
        assert_eq!(offsets(&model::zone("Europe/Amsterdam").unwrap(), 1_806_195_600)[0], (0, 7200));
    }

    #[test]
    fn what_the_widget_knows() {
        let alarm = |id, name: &str, next| Alarm { id, name: name.into(), hour: 7, minute: 0, days: [false; 7], next };
        let store = Store {
            worlds: vec!["America/New_York".into(), "Nowhere/Gone".into()],
            alarms: vec![alarm(1, "", Some(NOW + 900)), alarm(2, "Off", None), alarm(3, &"x".repeat(500), Some(NOW + 60)), alarm(4, "Past", Some(NOW - 60))],
            timer: 0,
        };
        let d = data(&store, true, &faces(&chosen(Path::new("/nowhere"))), false, NOW);
        assert_eq!(d["worlds"].as_array().unwrap().len(), 1);
        assert_eq!(d["worlds"][0]["name"], "New York");
        let names: Vec<&str> = d["alarms"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names, [&"x".repeat(NAME), "Alarm"]);
    }

    #[test]
    fn chosen_faces_and_second_hand() {
        let file = std::env::temp_dir().join(format!("splash-clock-faces-{}.json", std::process::id()));
        std::fs::write(&file, r#"{"face-small": "flip", "face-medium": "nope", "face-large": 3, "second-hand": "smooth"}"#).unwrap();
        let f = Value::from(faces(&chosen(&file)));
        assert_eq!(f, json!({ "small": "flip", "medium": "digital", "large": "numerals" }));
        assert!(smooth(&chosen(&file)));
        std::fs::write(&file, "{ nope").unwrap();
        assert_eq!(faces(&chosen(&file))["small"], "classic");
        assert!(!smooth(&chosen(&file)));
        std::fs::remove_file(file).unwrap();
    }

    /// Every face in Settings is one of the script's.
    #[test]
    fn script_has_the_faces() {
        let script = include_str!("../data/live/main.rhai");
        let declared: Value = serde_json::from_str(DECLARED).unwrap();
        for s in declared["groups"][0]["settings"].as_array().unwrap() {
            if s["key"] == "second-hand" {
                assert_eq!((&s["default"], &s["choices"][1]["value"]), (&json!("tick"), &json!("smooth")));
                continue;
            }
            for c in s["choices"].as_array().unwrap() {
                let face = c["value"].as_str().unwrap();
                assert!(face == "classic" || script.contains(&format!("\"{face}\" => {face}(c, t, look)")), "{face}");
            }
        }
    }
}
