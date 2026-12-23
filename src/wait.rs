//! A service of the user's session (`splash-clock --alarms`, without a
//! window) that starts Clock when an alarm is due and Clock does not run:
//! after a restart, or when it was quit. It also keeps the widget on the
//! desktop up to date (widget.rs).

use crate::model::{self, Store};
use crate::{gui, widget, APP_ID};
use gtk::{gio, gio::prelude::*, glib};
use std::ffi::OsStr;
use std::time::Duration;

/// Later than this it is a missed alarm; Clock rings until then, too.
pub const LATE: i64 = 300;

pub fn serve() -> glib::ExitCode {
    let bus = match gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("splash-clock: no session bus: {e}");
            return glib::ExitCode::FAILURE;
        }
    };
    let has = |name: &str| {
        bus.call_sync(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner", Some(&(name,).to_variant()), None, gio::DBusCallFlags::NONE, 5000, gio::Cancellable::NONE)
            .map(|v| v.get::<(bool,)>() == Some((true,)))
    };
    // a face chosen in Settings is there at once
    let main = glib::MainLoop::new(None, false);
    let m = main.clone();
    let _chosen = widget::watch(move || m.quit());
    loop {
        // the bus is gone: the session is over
        let Ok(running) = has(APP_ID) else { return glib::ExitCode::SUCCESS };
        let now = glib::real_time() / 1_000_000;
        // not Store::load: that moves a broken file, which is Clock's to do
        let store: Store = std::fs::read(model::data_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        widget::update(&store, gui::h24());
        let (due, next) = look(&store, now);
        let mut wait = next.map_or(60_000, |n| n * 1000 - glib::real_time() / 1000);
        if due && !running {
            // the desktop is there when it shows notifications
            if has("org.freedesktop.Notifications").unwrap_or(false) {
                start();
                // time to start, and to take the alarm
                wait = wait.max(20_000);
            } else {
                wait = wait.min(5000);
            }
        }
        // at most a minute: the clock may jump, the computer may sleep, alarms
        // may be changed
        let m = main.clone();
        let timer = glib::timeout_add_local(Duration::from_millis(wait.clamp(200, 60_000) as u64), move || {
            m.quit();
            glib::ControlFlow::Continue
        });
        main.run();
        timer.remove();
    }
}

/// Is an alarm ringing now; when is the next one?
pub fn look(s: &Store, now: i64) -> (bool, Option<i64>) {
    let all = || s.alarms.iter().filter_map(|a| a.next);
    (all().any(|n| n <= now && n >= now - LATE), all().filter(|n| *n > now).min())
}

/// Through systemd, which knows the display: this service started before it.
fn start() {
    let argv = ["systemd-run", "--user", "--collect", "--quiet", "--", "splash-clock"].map(OsStr::new);
    let r = gio::Subprocess::newv(&argv, gio::SubprocessFlags::NONE).and_then(|p| p.wait_check(gio::Cancellable::NONE));
    if let Err(e) = r {
        eprintln!("splash-clock: Clock did not start: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Alarm;

    #[test]
    fn what_rings() {
        let a = |next| Alarm { id: 1, name: String::new(), hour: 7, minute: 0, days: [false; 7], next };
        let s = |n: &[Option<i64>]| Store { alarms: n.iter().map(|n| a(*n)).collect(), ..Default::default() };
        assert_eq!(look(&s(&[]), 1000), (false, None));
        assert_eq!(look(&s(&[None, Some(1500), Some(1200)]), 1000), (false, Some(1200)));
        assert_eq!(look(&s(&[Some(1000), Some(1200)]), 1000), (true, Some(1200)));
        assert_eq!(look(&s(&[Some(700)]), 1000), (true, None));
        assert_eq!(look(&s(&[Some(699)]), 1000), (false, None));
    }
}
