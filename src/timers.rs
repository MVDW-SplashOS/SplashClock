//! Timers: set one up, or start a usual one; several can run.

use crate::alarms::time_spin;
use crate::gui::{page, Data};
use crate::model::duration;
use crate::ui;
use adw::prelude::*;

use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Timers {
    pub page: gtk::ScrolledWindow,
    pub start: gtk::Button,
    pub running: gtk::FlowBox,
    pub spins: [gtk::SpinButton; 3],
    name: gtk::Entry,
    data: Rc<Data>,
    timers: RefCell<Vec<Rc<Timer>>>,
    done: Box<dyn Fn(&str)>,
}

struct Timer {
    card: gtk::FlowBoxChild,
    left: gtk::Label,
    ring: gtk::DrawingArea,
    name: String,
    total: Duration,
    /// ends at; None: paused with `rest` to go
    ends: Cell<Option<Instant>>,
    rest: Cell<Duration>,
}

impl Timer {
    fn remaining(&self) -> Duration {
        self.ends.get().map_or(self.rest.get(), |e| e.saturating_duration_since(Instant::now()))
    }

    fn show(&self) {
        // 4.2 s left shows 5: zero is when it rings
        let r = self.remaining();
        let text = duration(r.as_secs() + (r.subsec_nanos() > 0) as u64);
        if self.left.label() != text {
            self.left.set_label(&text);
        }
        self.ring.queue_draw();
    }
}

impl Timers {
    pub fn new(data: Rc<Data>, done: impl Fn(&str) + 'static) -> Rc<Timers> {
        let last = data.store.borrow().timer;
        let last = if last == 0 { 5 * 60 } else { last } as i32;
        let spins = [time_spin(23, last / 3600, "Hours"), time_spin(59, last / 60 % 60, "Minutes"), time_spin(59, last % 60, "Seconds")];
        let set = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
        for (i, s) in spins.iter().enumerate() {
            if i > 0 {
                set.append(&gtk::Label::builder().label(":").css_classes(["timer-left"]).build());
            }
            set.append(s);
        }
        let presets = gtk::FlowBox::builder().halign(gtk::Align::Center).selection_mode(gtk::SelectionMode::None).max_children_per_line(6).column_spacing(6).row_spacing(6).build();
        let name = gtk::Entry::builder().placeholder_text("Name (optional)").halign(gtk::Align::Center).width_chars(22).build();
        let start = gtk::Button::builder().label("Start").halign(gtk::Align::Center).build();
        start.add_css_class("pill");
        start.add_css_class("suggested-action");
        let running = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).max_children_per_line(3).column_spacing(12).row_spacing(12).margin_bottom(12).visible(false).build();

        let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).valign(gtk::Align::Center).build();
        column.append(&running);
        column.append(&set);
        column.append(&presets);
        column.append(&name);
        column.append(&start);

        let t = Rc::new(Timers { page: page(&column), start, running, spins, name, data, timers: RefCell::default(), done: Box::new(done) });
        for m in [1u64, 2, 3, 5, 15, 30] {
            let b = gtk::Button::builder().label(format!("{m} min")).build();
            let weak = Rc::downgrade(&t);
            b.connect_clicked(move |_| {
                if let Some(t) = weak.upgrade() {
                    t.run(&t.name.text(), m * 60);
                }
            });
            presets.append(&b);
        }
        for s in &t.spins {
            let weak = Rc::downgrade(&t);
            s.connect_value_changed(move |_| {
                if let Some(t) = weak.upgrade() {
                    t.start.set_sensitive(t.seconds() > 0);
                }
            });
        }
        let weak = Rc::downgrade(&t);
        t.start.connect_clicked(move |_| {
            if let Some(t) = weak.upgrade() {
                let secs = t.seconds();
                t.data.edit(|s| s.timer = secs);
                t.run(&t.name.text(), secs);
            }
        });
        t
    }

    fn seconds(&self) -> u64 {
        self.spins.iter().fold(0, |a, s| a * 60 + s.value_as_int() as u64)
    }

    pub fn any_running(&self) -> bool {
        self.timers.borrow().iter().any(|t| t.ends.get().is_some())
    }

    pub fn run(self: &Rc<Self>, name: &str, seconds: u64) {
        if seconds == 0 {
            return;
        }
        self.name.set_text("");
        let total = Duration::from_secs(seconds);
        let left = gtk::Label::new(None);
        left.add_css_class("timer-left");
        let title = gtk::Label::builder().label(if name.is_empty() { format!("{} timer", duration(seconds)) } else { name.into() }).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(16).build();
        title.add_css_class("dim-label");
        let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
        texts.append(&left);
        texts.append(&title);
        let ring = gtk::DrawingArea::builder().content_width(170).content_height(170).build();
        ring.add_css_class("timer-ring");
        let face = gtk::Overlay::builder().child(&ring).halign(gtk::Align::Center).build();
        face.add_overlay(&texts);
        let pause = ui::icon_button("media-playback-pause-symbolic", "Pause");
        let restart = ui::icon_button("view-refresh-symbolic", "Start Again");
        let remove = ui::icon_button("user-trash-symbolic", "Remove");
        let buttons = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
        for b in [&restart, &pause, &remove] {
            b.add_css_class("circular");
            buttons.append(b);
        }
        let inner = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(14).margin_bottom(14).margin_start(14).margin_end(14).build();
        inner.append(&face);
        inner.append(&buttons);
        let card = gtk::Box::builder().build();
        card.add_css_class("card");
        inner.set_hexpand(true);
        card.append(&inner);
        let child = gtk::FlowBoxChild::builder().child(&card).focusable(false).build();

        let t = Rc::new(Timer { card: child.clone(), left, ring: ring.clone(), name: name.to_string(), total, ends: Cell::new(Some(Instant::now() + total)), rest: Cell::new(total) });
        let weak = Rc::downgrade(&t);
        ring.set_draw_func(move |area, cr, w, h| {
            let Some(t) = weak.upgrade() else { return };
            let part = t.remaining().as_secs_f64() / t.total.as_secs_f64();
            let (x, y, r) = (w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0 - 5.0);
            let c = area.color();
            cr.set_line_width(7.0);
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, 0.18);
            cr.arc(x, y, r, 0.0, TAU);
            let _ = cr.stroke();
            cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, 1.0);
            cr.arc(x, y, r, -PI / 2.0, -PI / 2.0 + TAU * part.clamp(0.0, 1.0));
            let _ = cr.stroke();
        });
        let weak = Rc::downgrade(&t);
        pause.connect_clicked(move |b| {
            let Some(t) = weak.upgrade() else { return };
            match t.ends.get() {
                Some(_) => {
                    t.rest.set(t.remaining());
                    t.ends.set(None);
                }
                None => t.ends.set(Some(Instant::now() + t.rest.get())),
            }
            let running = t.ends.get().is_some();
            b.set_icon_name(if running { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
            b.set_tooltip_text(Some(if running { "Pause" } else { "Resume" }));
            t.show();
        });
        let (weak, p) = (Rc::downgrade(&t), pause.clone());
        restart.connect_clicked(move |_| {
            let Some(t) = weak.upgrade() else { return };
            t.ends.set(Some(Instant::now() + t.total));
            p.set_icon_name("media-playback-pause-symbolic");
            t.show();
        });
        let (weak, this) = (Rc::downgrade(&t), Rc::downgrade(self));
        remove.connect_clicked(move |_| {
            if let (Some(t), Some(this)) = (weak.upgrade(), this.upgrade()) {
                this.drop_timer(&t);
            }
        });
        t.show();
        self.running.append(&child);
        self.running.set_visible(true);
        self.timers.borrow_mut().push(t);
    }

    fn drop_timer(&self, t: &Rc<Timer>) {
        self.running.remove(&t.card);
        self.timers.borrow_mut().retain(|x| !Rc::ptr_eq(x, t));
        self.running.set_visible(!self.timers.borrow().is_empty());
    }

    pub fn tick(&self) {
        let timers = self.timers.borrow().clone();
        for t in timers.iter().filter(|t| t.ends.get().is_some()) {
            if t.remaining().is_zero() {
                self.drop_timer(t);
                (self.done)(if t.name.is_empty() { "Timer" } else { &t.name });
            } else {
                t.show();
            }
        }
    }
}
