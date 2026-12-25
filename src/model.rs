//! What is kept on disk and the time arithmetic: no widgets here.

use gtk::glib::{self, DateTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// tz database names: Europe/Amsterdam
    pub worlds: Vec<String>,
    pub alarms: Vec<Alarm>,
    /// seconds of the timer set up last
    pub timer: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alarm {
    pub id: u64,
    pub name: String,
    pub hour: i32,
    pub minute: i32,
    /// Monday first; none set: rings once
    pub days: [bool; 7],
    /// unix time of the next ring; None: switched off
    pub next: Option<i64>,
}

pub fn data_file() -> PathBuf {
    glib::user_data_dir().join("splash-clock").join("clocks.json")
}

impl Store {
    pub fn load(path: &Path) -> Store {
        match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
                // keep what cannot be read instead of overwriting it
                let _ = std::fs::rename(path, path.with_extension("json.broken"));
                eprintln!("splash-clock: {}: {e}", path.display());
                Store::default()
            }),
            Err(_) => Store::default(),
        }
    }

    /// Through a temporary file: a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

impl Alarm {
    /// The first time after `now` the alarm is due. Days without this time
    /// (the clock jumps in spring) ring at the moment GLib maps it to.
    pub fn next_after(&self, now: &DateTime) -> Option<i64> {
        let once = !self.days.contains(&true);
        (0..=7).find_map(|d| {
            let day = now.add_days(d).ok()?;
            let at = DateTime::new(&now.timezone(), day.year(), day.month(), day.day_of_month(), self.hour, self.minute, 0.0).ok()?;
            let wanted = once || self.days[day.day_of_week() as usize - 1];
            (wanted && at.to_unix() > now.to_unix()).then(|| at.to_unix())
        })
    }

    /// "Every Day", "Weekdays", "Mon, Wed"; empty for a single ring.
    pub fn days_label(&self) -> String {
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        const FULL: [&str; 7] = ["Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"];
        let on: Vec<usize> = (0..7).filter(|i| self.days[*i]).collect();
        match on.as_slice() {
            [] => String::new(),
            [0, 1, 2, 3, 4, 5, 6] => "Every Day".into(),
            [0, 1, 2, 3, 4] => "Weekdays".into(),
            [5, 6] => "Weekends".into(),
            [d] => FULL[*d].into(),
            many => many.iter().map(|i| NAMES[*i]).collect::<Vec<_>>().join(", "),
        }
    }
}

/// "in 7 hours and 5 minutes", rounded up to the minute.
pub fn until(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 59) / 60;
    let (d, h, m) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    let part = |n: i64, unit: &str| (n > 0).then(|| format!("{n} {unit}{}", if n == 1 { "" } else { "s" }));
    let parts: Vec<String> = [part(d, "day"), part(h, "hour"), part(m, "minute").filter(|_| d == 0)].into_iter().flatten().collect();
    if parts.is_empty() { "now".into() } else { format!("in {}", parts.join(" and ")) }
}

/// How the day and time elsewhere relate to here: "Tomorrow, 9 hours later".
pub fn relative(here: &DateTime, there: &DateTime) -> String {
    let day = |t: &DateTime| (t.year(), t.day_of_year());
    let name = if day(there) == day(here) {
        "Today"
    } else if day(there) > day(here) {
        "Tomorrow"
    } else {
        "Yesterday"
    };
    let minutes = (there.utc_offset().0 - here.utc_offset().0) / 60_000_000;
    if minutes == 0 {
        return format!("{name}, same time");
    }
    let (h, m) = (minutes.abs() / 60, minutes.abs() % 60);
    let amount = match (h, m) {
        (0, m) => format!("{m} minutes"),
        (1, 0) => "1 hour".into(),
        (h, 0) => format!("{h} hours"),
        (h, m) => format!("{h}:{m:02} hours"),
    };
    format!("{name}, {amount} {}", if minutes > 0 { "later" } else { "earlier" })
}

#[derive(Clone, Debug, PartialEq)]
pub struct City {
    pub zone: String,
    pub name: String,
    pub country: String,
}

/// The cities of the tz database (zone.tab + iso3166.tab), by name.
pub fn cities(dir: &Path) -> Vec<City> {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let countries: std::collections::HashMap<String, String> =
        read("iso3166.tab").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(c, n)| (c.into(), n.into())).collect();
    let mut out: Vec<City> = read("zone.tab")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut f = l.split('\t');
            let (cc, zone) = (f.next()?, f.nth(1)?);
            Some(City { zone: zone.into(), name: city_name(zone), country: countries.get(cc).cloned().unwrap_or_default() })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// America/Argentina/Buenos_Aires -> Buenos Aires
pub fn city_name(zone: &str) -> String {
    zone.rsplit('/').next().unwrap_or(zone).replace('_', " ")
}

/// Cities whose name or country has a word starting with every word typed.
pub fn search<'a>(cities: &'a [City], text: &str) -> Vec<&'a City> {
    // both sides cut at the same places: Port-au-Prince
    const BETWEEN: [char; 4] = [' ', '-', '(', ')'];
    let words: Vec<String> = text.to_lowercase().split(|c: char| c.is_whitespace() || BETWEEN.contains(&c)).filter(|w| !w.is_empty()).map(Into::into).collect();
    let hit = |hay: &str, w: &str| hay.to_lowercase().split(BETWEEN).any(|h| h.starts_with(w));
    let mut found: Vec<&City> = cities.iter().filter(|c| words.iter().all(|w| hit(&c.name, w) || hit(&c.country, w))).collect();
    // cities before countries
    found.sort_by_key(|c| !words.iter().all(|w| hit(&c.name, w)));
    found
}

pub fn zone(name: &str) -> Option<TimeZone> {
    TimeZone::from_identifier(Some(name))
}

/// 24 or 12 hours, as the desktop's clock.
pub fn clock(t: &DateTime, h24: bool) -> String {
    let f = if h24 { "%H:%M" } else { "%-I:%M %p" };
    t.format(f).map(Into::into).unwrap_or_default()
}

/// 1:02:03, or 02:03 below an hour.
pub fn duration(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tz: &str, y: i32, mo: i32, d: i32, h: i32, mi: i32) -> DateTime {
        DateTime::new(&zone(tz).unwrap(), y, mo, d, h, mi, 0.0).unwrap()
    }

    fn alarm(hour: i32, minute: i32, days: &[usize]) -> Alarm {
        let mut a = Alarm { id: 1, name: "x".into(), hour, minute, days: [false; 7], next: None };
        days.iter().for_each(|d| a.days[*d] = true);
        a
    }

    const AMS: &str = "Europe/Amsterdam";

    #[test]
    fn next_ring() {
        // 2026-12-12 is a Saturday
        let now = at(AMS, 2026, 12, 12, 10, 0);
        assert_eq!(alarm(11, 0, &[]).next_after(&now), Some(at(AMS, 2026, 12, 12, 11, 0).to_unix()));
        assert_eq!(alarm(9, 0, &[]).next_after(&now), Some(at(AMS, 2026, 12, 13, 9, 0).to_unix()));
        // exactly now is tomorrow: it just rang
        assert_eq!(alarm(10, 0, &[]).next_after(&now), Some(at(AMS, 2026, 12, 13, 10, 0).to_unix()));
        assert_eq!(alarm(7, 30, &[0, 1, 2, 3, 4]).next_after(&now), Some(at(AMS, 2026, 12, 14, 7, 30).to_unix()));
        // only Saturdays, already past: next week
        assert_eq!(alarm(9, 0, &[5]).next_after(&now), Some(at(AMS, 2026, 12, 19, 9, 0).to_unix()));
    }

    #[test]
    fn daylight_saving() {
        // the night of 28 March 2027 the clock jumps from 2:00 to 3:00
        let eve = at(AMS, 2027, 3, 27, 22, 0);
        assert_eq!(alarm(7, 0, &[]).next_after(&eve).unwrap() - eve.to_unix(), 8 * 3600);
        assert!(alarm(2, 30, &[]).next_after(&eve).unwrap() > eve.to_unix());
    }

    #[test]
    fn labels() {
        assert_eq!(alarm(7, 0, &[]).days_label(), "");
        assert_eq!(alarm(7, 0, &[0, 1, 2, 3, 4]).days_label(), "Weekdays");
        assert_eq!(alarm(7, 0, &[5, 6]).days_label(), "Weekends");
        assert_eq!(alarm(7, 0, &[2]).days_label(), "Wednesdays");
        assert_eq!(alarm(7, 0, &[0, 2]).days_label(), "Mon, Wed");
        assert_eq!(until(7 * 3600 + 300), "in 7 hours and 5 minutes");
        assert_eq!(until(30), "in 1 minute");
        assert_eq!(until(2 * 86400 + 3600), "in 2 days and 1 hour");
        assert_eq!(duration(59), "00:59");
        assert_eq!(duration(3723), "1:02:03");
    }

    #[test]
    fn other_places() {
        let here = at(AMS, 2026, 12, 12, 23, 0);
        let there = |z: &str| relative(&here, &here.to_timezone(&zone(z).unwrap()).unwrap());
        assert_eq!(there("Asia/Tokyo"), "Tomorrow, 8 hours later");
        assert_eq!(there("America/New_York"), "Today, 6 hours earlier");
        assert_eq!(there("Europe/Paris"), "Today, same time");
        assert_eq!(there("Asia/Kolkata"), "Tomorrow, 4:30 hours later");
        // across new year
        let here = at(AMS, 2026, 12, 31, 23, 0);
        assert_eq!(relative(&here, &here.to_timezone(&zone("Asia/Tokyo").unwrap()).unwrap()), "Tomorrow, 8 hours later");
        assert_eq!(clock(&here, true), "23:00");
        assert_eq!(clock(&here, false), "11:00 PM");
        assert!(zone("Nowhere/Nope").is_none());
    }

    #[test]
    fn city_search() {
        let all = cities(Path::new("/usr/share/zoneinfo"));
        assert!(all.len() > 300, "{}", all.len());
        assert_eq!(search(&all, "new y")[0].zone, "America/New_York");
        assert_eq!(search(&all, "amster")[0].zone, "Europe/Amsterdam");
        assert!(search(&all, "japan").iter().any(|c| c.name == "Tokyo"));
        // as the list itself writes them
        assert_eq!(search(&all, "Port-au-Prince")[0].zone, "America/Port-au-Prince");
        assert!(search(&all, "guinea-bissau").iter().any(|c| c.name == "Bissau"));
        assert!(search(&all, "qqqq").is_empty());
    }

    #[test]
    fn storage() {
        let dir = std::env::temp_dir().join(format!("splash-clock-model-{}", std::process::id()));
        let file = dir.join("clocks.json");
        assert_eq!(Store::load(&file), Store::default());
        let s = Store { worlds: vec![AMS.into()], alarms: vec![alarm(7, 5, &[1])], timer: 300 };
        s.save(&file).unwrap();
        assert_eq!(Store::load(&file), s);
        std::fs::write(&file, "{ nope").unwrap();
        assert_eq!(Store::load(&file), Store::default());
        assert!(dir.join("clocks.json.broken").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
