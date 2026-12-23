//! The window under Xvfb, driven like a user would.

use adw::prelude::*;
use gtk::{gio, glib};
use splash_clock::gui::{self, Data, Window};
use splash_clock::model::{Alarm, Store};
use splash_clock::ui;

fn settle(ms: u64) {
    let ctx = glib::MainContext::default();
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while std::time::Instant::now() < end {
        while ctx.iteration(false) {}
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// `SPLASH_SHOTS=<dir>`: keep pictures of the windows.
fn shot(w: &impl IsA<gtk::Widget>, name: &str) {
    if let Some(dir) = std::env::var_os("SPLASH_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        w.queue_draw();
        assert!((0..40).any(|_| {
            settle(50);
            ui::screenshot(w, &path)
        }));
    }
}

/// Warnings and criticals from GTK fail the test.
fn strict() {
    glib::log_set_writer_func(|level, fields| {
        if matches!(level, glib::LogLevel::Critical | glib::LogLevel::Warning) {
            let msg = fields.iter().find(|f| f.key() == "MESSAGE").and_then(|f| f.value_str()).unwrap_or("").to_string();
            // the test display has no portals and no notification daemon
            if !["portal", "Vulkan", "EGL", "a11y", "accessib", "dconf", "org.freedesktop.Notifications"].iter().any(|s| msg.contains(s)) {
                eprintln!("GTK complained: {msg}");
                std::process::abort();
            }
        }
        glib::LogWriterOutput::Handled
    });
}

fn rows(l: &gtk::ListBox) -> Vec<gtk::ListBoxRow> {
    (0..).map_while(|i| l.row_at_index(i)).collect()
}

fn main() {
    strict();
    let home = std::env::temp_dir().join(format!("splash-clock-{}", std::process::id()));
    std::env::set_var("XDG_CACHE_HOME", home.join("cache"));
    // where the widget's data goes, and its faces come from
    std::env::set_var("XDG_DATA_HOME", home.join("data"));
    std::env::set_var("XDG_CONFIG_HOME", home.join("config"));
    adw::init().expect("a display");
    let app = adw::Application::builder().application_id("com.splashos.Clock.Test").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_startup(gui::startup);
    app.register(gio::Cancellable::NONE).unwrap();
    let file = home.join("clocks.json");
    let now = gui::now().to_unix();
    let alarm = |id, name: &str, hour, days, next| Alarm { id, name: name.into(), hour, minute: 30, days, next };
    // one alarm went by last night, one is off
    Store { worlds: vec!["Asia/Tokyo".into(), "Nowhere/Gone".into()], alarms: vec![alarm(1, "Missed", 3, [true; 7], Some(now - 9000)), alarm(2, "Gym", 18, [false; 7], None)], timer: 90 }.save(&file).unwrap();

    let w = Window::new(&app, Data::open(file.clone()));
    w.window.present();
    settle(300);
    // world clocks; an unknown zone is skipped
    assert_eq!(rows(&w.worlds.list).len(), 1);
    w.worlds.add_zone("America/New_York");
    w.worlds.add_zone("America/New_York");
    assert_eq!(rows(&w.worlds.list).len(), 2);
    // the widget has them too
    let widget = || std::fs::read_to_string(home.join("data/splashos/live/com.splashos.Clock/data.json")).unwrap();
    assert!(widget().contains("Tokyo") && widget().contains("New York") && !widget().contains("Gym"));
    shot(&w.window, "world");
    w.worlds.add();
    settle(400);
    shot(&w.window, "world-add");
    w.window.visible_dialog().expect("the city dialog").close();
    settle(300);

    // the missed alarm is set for its next day, and did not ring
    w.stack.set_visible_child_name("alarms");
    assert!(!w.is_ringing());
    let next = Store::load(&file).alarms[0].next.unwrap();
    assert!(next > now && next <= now + 86400 + 3600);
    w.alarms.put(alarm(3, "Work", 7, [true, true, true, true, true, false, false], None));
    assert_eq!(rows(&w.alarms.list).len(), 3);
    assert!(widget().contains("Work"));
    settle(200);
    shot(&w.window, "alarms");
    w.alarms.edit(Some(Store::load(&file).alarms[2].clone()));
    settle(400);
    shot(&w.window, "alarm-edit");
    w.window.visible_dialog().unwrap().close();
    settle(300);
    w.alarms.remove(1);

    // at the time of an alarm it rings; snoozing sets it ten minutes on
    let due = Store::load(&file).alarms.iter().find(|a| a.name == "Work").unwrap().next.unwrap();
    w.tick(due - 1);
    assert!(!w.is_ringing());
    w.tick(due);
    assert!(w.is_ringing());
    w.tick(due + 1);
    settle(300);
    shot(&w.window, "ringing");
    w.ring_snooze.emit_clicked();
    assert!(!w.is_ringing());
    let snoozed = Store::load(&file).alarms.iter().find(|a| a.name == "Work").unwrap().next.unwrap();
    assert!((snoozed - gui::now().to_unix() - gui::SNOOZE_SECONDS).abs() <= 1);

    // stopwatch
    w.stack.set_visible_child_name("stopwatch");
    let s = &w.stopwatch;
    s.start.emit_clicked();
    settle(350);
    s.lap.emit_clicked();
    settle(250);
    s.lap.emit_clicked();
    s.start.emit_clicked();
    let stopped = s.elapsed();
    assert!((550..1500).contains(&stopped.as_millis()), "{stopped:?}");
    settle(150);
    assert_eq!(s.elapsed(), stopped);
    assert_eq!(rows(&s.laps).len(), 2);
    shot(&w.window, "stopwatch");
    s.lap.emit_clicked();
    assert!(s.elapsed().is_zero());

    // timers: the last one's time is remembered; a done one rings
    w.stack.set_visible_child_name("timer");
    assert_eq!(w.timers.spins.iter().map(|s| s.value_as_int()).collect::<Vec<_>>(), [0, 1, 30]);
    w.timers.run("Tea", 180);
    w.timers.run("Eggs", 1);
    settle(400);
    shot(&w.window, "timer");
    settle(1100);
    assert!(w.is_ringing() && !w.ring_snooze.is_visible());
    w.ring_stop.emit_clicked();
    assert!(!w.is_ringing() && w.timers.any_running());

    // closing hides it while something is set, then it goes
    w.window.close();
    settle(100);
    assert!(!w.window.is_visible() && app.windows().len() == 1);
    for a in Store::load(&file).alarms {
        w.alarms.remove(a.id);
    }
    w.timers.running.first_child().unwrap();
    drop(w);
    app.windows()[0].clone().downcast::<gtk::Window>().unwrap().destroy();
    settle(100);
    assert!(app.windows().is_empty());
    let _ = std::fs::remove_dir_all(home);
    println!("gui: all passed");
}
