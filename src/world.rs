//! World clocks: here, large, and the cities below it.

use crate::gui::{boxed_list, now, page, Data};
use crate::model::{self, City};
use crate::ui;
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Worlds {
    pub page: gtk::ScrolledWindow,
    pub list: gtk::ListBox,
    face: gtk::Label,
    date: gtk::Label,
    data: Rc<Data>,
    rows: RefCell<Vec<(glib::TimeZone, adw::ActionRow, gtk::Label)>>,
    /// the minute on display
    shown: Cell<i64>,
}

impl Worlds {
    pub fn new(data: Rc<Data>) -> Rc<Worlds> {
        let face = gtk::Label::new(None);
        face.add_css_class("clock-face");
        let date = gtk::Label::builder().margin_bottom(24).build();
        date.add_css_class("clock-date");
        let list = boxed_list();
        let hint = gtk::Label::builder().label("Add a city to see its time here").css_classes(["dim-label"]).build();
        // an empty list would still draw its edge
        list.bind_property("visible", &hint, "visible").invert_boolean().sync_create().build();
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&face);
        column.append(&date);
        column.append(&hint);
        column.append(&list);
        let w = Rc::new(Worlds { page: page(&column), list, face, date, data, rows: RefCell::default(), shown: Cell::new(0) });
        w.rebuild();
        w
    }

    pub fn tick(&self) {
        let t = now();
        if self.shown.replace(t.to_unix() / 60) != t.to_unix() / 60 {
            self.update(&t);
        }
    }

    fn update(&self, here: &glib::DateTime) {
        self.face.set_label(&model::clock(here, self.data.h24));
        self.date.set_label(&here.format("%A, %-d %B").unwrap_or_default());
        for (zone, row, time) in self.rows.borrow().iter() {
            let Ok(there) = here.to_timezone(zone) else { continue };
            row.set_subtitle(&model::relative(here, &there));
            time.set_label(&model::clock(&there, self.data.h24));
        }
    }

    fn rebuild(self: &Rc<Self>) {
        self.list.remove_all();
        let mut rows = Vec::new();
        for name in &self.data.store.borrow().worlds {
            let Some(zone) = model::zone(name) else { continue };
            let row = adw::ActionRow::builder().title(glib::markup_escape_text(&model::city_name(name))).build();
            let time = gtk::Label::new(None);
            time.add_css_class("row-time");
            row.add_suffix(&time);
            let remove = ui::icon_button("user-trash-symbolic", "Remove");
            remove.add_css_class("flat");
            remove.set_valign(gtk::Align::Center);
            let (weak, name) = (Rc::downgrade(self), name.clone());
            remove.connect_clicked(move |_| {
                if let Some(w) = weak.upgrade() {
                    w.data.edit(|s| s.worlds.retain(|z| *z != name));
                    w.rebuild();
                }
            });
            row.add_suffix(&remove);
            self.list.append(&row);
            rows.push((zone, row, time));
        }
        self.list.set_visible(!rows.is_empty());
        self.rows.replace(rows);
        self.update(&now());
    }

    pub fn add_zone(self: &Rc<Self>, zone: &str) {
        self.data.edit(|s| {
            if !s.worlds.iter().any(|z| z == zone) {
                s.worlds.push(zone.into());
            }
        });
        self.rebuild();
    }

    /// The city search dialog.
    pub fn add(self: &Rc<Self>) {
        let cities: Rc<Vec<City>> = Rc::new(model::cities(std::path::Path::new("/usr/share/zoneinfo")));
        let search = gtk::SearchEntry::builder().placeholder_text("Search for a city or country").hexpand(true).build();
        let results = boxed_list();
        results.set_valign(gtk::Align::Start);
        let header = adw::HeaderBar::builder().title_widget(&adw::Clamp::builder().maximum_size(320).child(&search).build()).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&page(&results)));
        let dialog = adw::Dialog::builder().title("Add World Clock").content_width(420).content_height(480).child(&view).build();

        let shown: Rc<RefCell<Vec<String>>> = Rc::default();
        let fill = {
            let (results, shown) = (results.clone(), shown.clone());
            move |text: &str| {
                results.remove_all();
                let here = now();
                let found: Vec<City> = model::search(&cities, text).into_iter().take(40).cloned().collect();
                for c in &found {
                    let row = adw::ActionRow::builder().title(glib::markup_escape_text(&c.name)).subtitle(glib::markup_escape_text(&c.country)).activatable(true).build();
                    if let Some(t) = model::zone(&c.zone).and_then(|z| here.to_timezone(&z).ok()) {
                        let l = gtk::Label::new(Some(&model::clock(&t, true)));
                        l.add_css_class("dim-label");
                        l.add_css_class("numeric");
                        row.add_suffix(&l);
                    }
                    results.append(&row);
                }
                shown.replace(found.into_iter().map(|c| c.zone).collect());
            }
        };
        fill("");
        search.connect_search_changed(move |s| fill(&s.text()));
        let (weak, d) = (Rc::downgrade(self), dialog.clone());
        results.connect_row_activated(move |_, row| {
            let zone = shown.borrow().get(row.index() as usize).cloned();
            if let (Some(w), Some(zone)) = (weak.upgrade(), zone) {
                w.add_zone(&zone);
            }
            d.close();
        });
        let r = results.clone();
        search.connect_activate(move |_| {
            if let Some(row) = r.row_at_index(0) {
                row.emit_by_name::<()>("activate", &[]);
            }
        });
        dialog.present(Some(&self.page));
        search.grab_focus();
    }
}
