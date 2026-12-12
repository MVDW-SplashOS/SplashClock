//! The alarm list and its editor.

use crate::gui::{boxed_list, now, page, Data};
use crate::model::{self, Alarm};

use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Alarms {
    pub page: gtk::Stack,
    pub list: gtk::ListBox,
    data: Rc<Data>,
    /// id, its subtitle row
    rows: RefCell<Vec<(u64, adw::ActionRow)>>,
}

impl Alarms {
    pub fn new(data: Rc<Data>) -> Rc<Alarms> {
        let list = boxed_list();
        list.set_valign(gtk::Align::Start);
        let empty = adw::StatusPage::builder().icon_name("alarm-symbolic").title("No Alarms").description("They ring also when Clock is closed, but do not wake a sleeping computer.").build();
        let button = gtk::Button::builder().label("Add Alarm").halign(gtk::Align::Center).action_name("win.new").build();
        button.add_css_class("pill");
        button.add_css_class("suggested-action");
        empty.set_child(Some(&button));
        let stack = gtk::Stack::new();
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&page(&list), Some("list"));
        let a = Rc::new(Alarms { page: stack, list, data, rows: RefCell::default() });
        a.rebuild();
        a
    }

    pub fn any_set(&self) -> bool {
        self.data.store.borrow().alarms.iter().any(|a| a.next.is_some())
    }

    pub fn time_label(&self, a: &Alarm) -> String {
        let t = now();
        glib::DateTime::new(&glib::TimeZone::local(), t.year(), t.month(), t.day_of_month(), a.hour, a.minute, 0.0).map(|t| model::clock(&t, self.data.h24)).unwrap_or_default()
    }

    /// Alarms that went by while the app was not running, by name; they are
    /// set for their next day (or off) without ringing.
    pub fn take_missed(self: &Rc<Self>, unix: i64) -> Vec<String> {
        // a ring of up to five minutes ago still rings
        let late = |a: &Alarm| a.next.is_some_and(|n| n < unix - crate::wait::LATE);
        if !self.data.store.borrow().alarms.iter().any(late) {
            return Vec::new();
        }
        let t = now();
        let missed = self.data.edit(|s| {
            s.alarms
                .iter_mut()
                .filter(|a| late(a))
                .map(|a| {
                    a.next = if a.days.contains(&true) { a.next_after(&t) } else { None };
                    if a.name.is_empty() { format!("{:02}:{:02}", a.hour, a.minute) } else { a.name.clone() }
                })
                .collect()
        });
        self.rebuild();
        missed
    }

    /// The alarms to ring now. They move on to their next day, or switch off.
    pub fn due(self: &Rc<Self>, unix: i64) -> Vec<Alarm> {
        let is_due = |a: &Alarm| a.next.is_some_and(|n| n <= unix);
        if !self.data.store.borrow().alarms.iter().any(is_due) {
            return Vec::new();
        }
        let t = glib::DateTime::from_unix_local(unix).unwrap_or_else(|_| now());
        let due = self.data.edit(|s| {
            s.alarms
                .iter_mut()
                .filter(|a| is_due(a))
                .map(|a| {
                    let rang = a.clone();
                    a.next = if a.days.contains(&true) { a.next_after(&t) } else { None };
                    rang
                })
                .collect()
        });
        self.rebuild();
        due
    }

    pub fn snooze(self: &Rc<Self>, id: u64, until: i64) {
        self.data.edit(|s| {
            if let Some(a) = s.alarms.iter_mut().find(|a| a.id == id) {
                // never later than the next regular ring
                a.next = Some(a.next.map_or(until, |n| n.min(until)));
            }
        });
        self.rebuild();
    }

    fn rebuild(self: &Rc<Self>) {
        self.list.remove_all();
        let mut rows = Vec::new();
        let mut alarms = self.data.store.borrow().alarms.clone();
        alarms.sort_by_key(|a| (a.hour, a.minute));
        for a in &alarms {
            let row = adw::ActionRow::builder().title(glib::markup_escape_text(if a.name.is_empty() { "Alarm" } else { &a.name })).activatable(true).build();
            let time = gtk::Label::new(Some(&self.time_label(a)));
            time.add_css_class("row-time");
            row.add_prefix(&time);
            let switch = gtk::Switch::builder().active(a.next.is_some()).valign(gtk::Align::Center).tooltip_text("Switch Alarm On or Off").build();
            row.add_suffix(&switch);
            let (weak, id) = (Rc::downgrade(self), a.id);
            switch.connect_active_notify(move |s| {
                if let Some(this) = weak.upgrade() {
                    this.set_active(id, s.is_active());
                }
            });
            let weak = Rc::downgrade(self);
            row.connect_activated(move |_| {
                if let Some(this) = weak.upgrade() {
                    let alarm = this.data.store.borrow().alarms.iter().find(|a| a.id == id).cloned();
                    if let Some(a) = alarm {
                        this.edit(Some(a));
                    }
                }
            });
            self.list.append(&row);
            rows.push((id, row));
        }
        self.rows.replace(rows);
        self.page.set_visible_child_name(if alarms.is_empty() { "empty" } else { "list" });
        self.subtitles();
    }

    fn subtitles(&self) {
        let unix = now().to_unix();
        let store = self.data.store.borrow();
        for (id, row) in self.rows.borrow().iter() {
            let Some(a) = store.alarms.iter().find(|a| a.id == *id) else { continue };
            let next = a.next.map(|n| format!("Rings {}", model::until(n - unix)));
            let parts: Vec<String> = [a.days_label(), next.unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect();
            row.set_subtitle(&parts.join(" · "));
            if a.next.is_some() { row.remove_css_class("off") } else { row.add_css_class("off") }
        }
    }

    pub fn set_active(&self, id: u64, on: bool) {
        self.data.edit(|s| {
            if let Some(a) = s.alarms.iter_mut().find(|a| a.id == id) {
                a.next = if on { a.next_after(&now()) } else { None };
            }
        });
        self.subtitles();
    }

    /// Add the alarm, or replace the one with its id; it is switched on.
    pub fn put(self: &Rc<Self>, mut a: Alarm) {
        a.next = a.next_after(&now());
        self.data.edit(|s| match s.alarms.iter_mut().find(|x| x.id == a.id) {
            Some(x) => *x = a,
            None => s.alarms.push(a),
        });
        self.rebuild();
    }

    pub fn remove(self: &Rc<Self>, id: u64) {
        self.data.edit(|s| s.alarms.retain(|a| a.id != id));
        self.rebuild();
    }

    pub fn add(self: &Rc<Self>) {
        self.edit(None);
    }

    /// The editor; `None` makes a new alarm, a quarter of an hour ahead.
    pub fn edit(self: &Rc<Self>, alarm: Option<Alarm>) {
        let is_new = alarm.is_none();
        let t = now();
        let a = alarm.unwrap_or_else(|| Alarm { id: self.data.store.borrow().alarms.iter().map(|a| a.id).max().unwrap_or(0) + 1, name: String::new(), hour: (t.hour() + 1) % 24, minute: 0, days: [false; 7], next: None });

        let hour = time_spin(23, a.hour, "Hour");
        let minute = time_spin(59, a.minute, "Minute");
        let times = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
        times.append(&hour);
        times.append(&gtk::Label::builder().label(":").css_classes(["timer-left"]).build());
        times.append(&minute);

        let name = adw::EntryRow::builder().title("Name").text(&a.name).build();
        let days = gtk::Box::builder().spacing(6).halign(gtk::Align::Center).margin_top(8).margin_bottom(8).build();
        let toggles: Vec<gtk::ToggleButton> = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
            .iter()
            .zip(a.days)
            .map(|(n, on)| {
                let b = gtk::ToggleButton::builder().label(&n[..1]).tooltip_text(*n).active(on).build();
                b.add_css_class("circular");
                b.add_css_class("day");
                days.append(&b);
                b
            })
            .collect();
        let group = adw::PreferencesGroup::new();
        group.add(&name);
        let repeat = adw::PreferencesGroup::builder().title("Repeat").build();
        repeat.add(&gtk::ListBoxRow::builder().activatable(false).child(&days).build());

        let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).build();
        column.append(&times);
        column.append(&group);
        column.append(&repeat);

        let cancel = gtk::Button::with_label("Cancel");
        let save = gtk::Button::with_label(if is_new { "Add" } else { "Done" });
        save.add_css_class("suggested-action");
        let header = adw::HeaderBar::builder().show_end_title_buttons(false).show_start_title_buttons(false).build();
        header.pack_start(&cancel);
        header.pack_end(&save);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&page(&column)));
        let dialog = adw::Dialog::builder().title(if is_new { "New Alarm" } else { "Edit Alarm" }).content_width(400).content_height(if is_new { 400 } else { 460 }).child(&view).default_widget(&save).build();
        if !is_new {
            let remove = gtk::Button::builder().label("Remove Alarm").halign(gtk::Align::Center).build();
            remove.add_css_class("destructive-action");
            remove.add_css_class("pill");
            column.append(&remove);
            let (weak, d, id) = (Rc::downgrade(self), dialog.clone(), a.id);
            remove.connect_clicked(move |_| {
                if let Some(this) = weak.upgrade() {
                    this.remove(id);
                }
                d.close();
            });
        }
        let d = dialog.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
        let (weak, d) = (Rc::downgrade(self), dialog.clone());
        save.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                let mut days = [false; 7];
                toggles.iter().enumerate().for_each(|(i, t)| days[i] = t.is_active());
                this.put(Alarm { id: a.id, name: name.text().trim().into(), hour: hour.value_as_int(), minute: minute.value_as_int(), days, next: None });
            }
            d.close();
        });
        dialog.present(Some(&self.page));
    }
}

/// A large two-digit spin button that wraps around.
pub fn time_spin(max: i32, value: i32, label: &str) -> gtk::SpinButton {
    let s = gtk::SpinButton::builder()
        .orientation(gtk::Orientation::Vertical)
        .adjustment(&gtk::Adjustment::new(value as f64, 0.0, max as f64, 1.0, 5.0, 0.0))
        .wrap(true)
        .numeric(true)
        .width_chars(2)
        .build();
    s.add_css_class("time-spin");
    s.update_property(&[gtk::accessible::Property::Label(label)]);
    s.connect_output(|s| {
        s.set_text(&format!("{:02}", s.value_as_int()));
        glib::Propagation::Stop
    });
    s
}
