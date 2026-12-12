//! The stopwatch and its laps.

use crate::gui::{boxed_list, page};
use crate::model::duration;
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Stopwatch {
    pub page: gtk::ScrolledWindow,
    pub start: gtk::Button,
    pub lap: gtk::Button,
    pub laps: gtk::ListBox,
    face: gtk::Label,
    /// running since; before that, `before` had already passed
    since: Cell<Option<Instant>>,
    before: Cell<Duration>,
    splits: RefCell<Vec<Duration>>,
}

/// 01:02.3
fn face(d: Duration) -> String {
    format!("{}<span size=\"60%\">.{}</span>", duration(d.as_secs()), d.subsec_millis() / 100)
}

fn exact(d: Duration) -> String {
    format!("{}.{:02}", duration(d.as_secs()), d.subsec_millis() / 10)
}

impl Stopwatch {
    pub fn new() -> Rc<Stopwatch> {
        let face_label = gtk::Label::builder().use_markup(true).label(face(Duration::ZERO)).margin_top(24).margin_bottom(24).build();
        face_label.add_css_class("clock-face");
        let pill = |label: &str| {
            let b = gtk::Button::builder().label(label).width_request(120).build();
            b.add_css_class("pill");
            b
        };
        let (start, lap) = (pill("Start"), pill("Lap"));
        start.add_css_class("suggested-action");
        lap.set_sensitive(false);
        let buttons = gtk::Box::builder().spacing(18).halign(gtk::Align::Center).margin_bottom(24).build();
        buttons.append(&start);
        buttons.append(&lap);
        let laps = boxed_list();
        laps.set_visible(false);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&face_label);
        column.append(&buttons);
        column.append(&laps);
        let s = Rc::new(Stopwatch { page: page(&column), start, lap, laps, face: face_label, since: Cell::new(None), before: Cell::default(), splits: RefCell::default() });
        let weak = Rc::downgrade(&s);
        s.start.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.toggle();
            }
        });
        let weak = Rc::downgrade(&s);
        s.lap.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                if s.since.get().is_some() { s.add_lap() } else { s.reset() }
            }
        });
        s
    }

    pub fn elapsed(&self) -> Duration {
        self.before.get() + self.since.get().map_or(Duration::ZERO, |t| t.elapsed())
    }

    fn toggle(self: &Rc<Self>) {
        if self.since.get().is_some() {
            self.before.set(self.elapsed());
            self.since.set(None);
        } else {
            self.since.set(Some(Instant::now()));
            // drawn with the frames, only while running and visible
            let weak = Rc::downgrade(self);
            self.face.add_tick_callback(move |l, _| match weak.upgrade().filter(|s| s.since.get().is_some()) {
                Some(s) => {
                    l.set_markup(&face(s.elapsed()));
                    glib::ControlFlow::Continue
                }
                None => glib::ControlFlow::Break,
            });
        }
        self.update();
    }

    fn reset(&self) {
        self.before.set(Duration::ZERO);
        self.splits.borrow_mut().clear();
        self.laps.remove_all();
        self.laps.set_visible(false);
        self.update();
    }

    fn update(&self) {
        let running = self.since.get().is_some();
        let started = running || !self.before.get().is_zero();
        self.start.set_label(if running { "Pause" } else if started { "Resume" } else { "Start" });
        if running { self.start.remove_css_class("suggested-action") } else { self.start.add_css_class("suggested-action") }
        self.lap.set_label(if running || !started { "Lap" } else { "Reset" });
        self.lap.set_sensitive(started);
        self.face.set_markup(&face(self.elapsed()));
    }

    fn add_lap(&self) {
        let total = self.elapsed();
        let mut splits = self.splits.borrow_mut();
        let this = total - splits.last().copied().unwrap_or_default();
        splits.push(total);
        let row = adw::ActionRow::builder().title(format!("Lap {}", splits.len())).build();
        for (text, class) in [(format!("+{}", exact(this)), "numeric"), (exact(total), "dim-label")] {
            let l = gtk::Label::builder().label(&text).css_classes([class, "numeric"]).build();
            row.add_suffix(&l);
        }
        // the newest on top
        self.laps.prepend(&row);
        self.laps.set_visible(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces() {
        assert_eq!(face(Duration::from_millis(62_345)), "01:02<span size=\"60%\">.3</span>");
        assert_eq!(exact(Duration::from_millis(3_601_050)), "1:00:01.05");
    }
}
