//! The window: four views, and the ringing page that covers them.

use crate::model::{self, Store};
use crate::sound::Bell;
use crate::{alarms::Alarms, stopwatch::Stopwatch, timers::Timers, ui, widget, world::Worlds, APP_ID};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::Duration;

/// An unanswered alarm gives up after this long.
const RING_SECONDS: i64 = 5 * 60;
pub const SNOOZE_SECONDS: i64 = 10 * 60;

/// The store, shared by the views.
pub struct Data {
    pub store: RefCell<Store>,
    path: PathBuf,
    pub h24: bool,
}

impl Data {
    pub fn open(path: PathBuf) -> Rc<Data> {
        let data = Data { store: RefCell::new(Store::load(&path)), path, h24: h24() };
        widget::update(&data.store.borrow(), data.h24);
        Rc::new(data)
    }

    /// Change the store and write it.
    pub fn edit<T>(&self, f: impl FnOnce(&mut Store) -> T) -> T {
        let r = f(&mut self.store.borrow_mut());
        if let Err(e) = self.store.borrow().save(&self.path) {
            glib::g_warning!("splash-clock", "cannot save {}: {e}", self.path.display());
        }
        widget::update(&self.store.borrow(), self.h24);
        r
    }
}

/// The desktop's clock format; 24 hours without its schema.
pub fn h24() -> bool {
    const ID: &str = "org.gnome.desktop.interface";
    gio::SettingsSchemaSource::default().and_then(|s| s.lookup(ID, true)).filter(|s| s.has_key("clock-format")).is_none_or(|_| gio::Settings::new(ID).string("clock-format") == "24h")
}

pub fn now() -> glib::DateTime {
    glib::DateTime::now_local().expect("the current time")
}

pub fn startup(app: &adw::Application) {
    ui::style(include_str!("style.css"));
    ui::about!(app, APP_ID, "Clock");
    let a = app.clone();
    ui::action(app, app, "app", "quit", &["<Control>q"], move || a.quit());
    let a = app.clone();
    ui::action(app, app, "app", "widget-settings", &[], move || widget::settings(&a));
    app.set_accels_for_action("window.close", &["<Control>w"]);
    app.set_accels_for_action("win.new", &["<Control>n"]);
}

pub fn activate(app: &adw::Application) {
    // the window may only be hidden: an alarm is set
    match app.windows().first() {
        Some(w) => w.present(),
        None => Window::new(app, Data::open(model::data_file())).window.present(),
    }
}

/// What the ringing page shows.
pub struct Ringing {
    pub title: String,
    pub detail: String,
    /// the id of the alarm to snooze; timers have none
    pub alarm: Option<u64>,
    since: i64,
    _bell: Bell,
}

pub struct Window {
    pub window: adw::ApplicationWindow,
    pub stack: adw::ViewStack,
    pub worlds: Rc<Worlds>,
    pub alarms: Rc<Alarms>,
    pub stopwatch: Rc<Stopwatch>,
    pub timers: Rc<Timers>,
    pub ring_stop: gtk::Button,
    pub ring_snooze: gtk::Button,
    pages: gtk::Stack,
    ring_title: gtk::Label,
    ring_detail: gtk::Label,
    ringing: RefCell<Vec<Ringing>>,
    toasts: adw::ToastOverlay,
    ticking: Cell<bool>,
}

impl Window {
    pub fn new(app: &adw::Application, data: Rc<Data>) -> Rc<Window> {
        let toasts = adw::ToastOverlay::new();
        let w = Rc::new_cyclic(|weak: &Weak<Window>| {
            let worlds = Worlds::new(data.clone());
            let alarms = Alarms::new(data.clone());
            let stopwatch = Stopwatch::new();
            let timers = Timers::new(data.clone(), {
                let weak = weak.clone();
                move |name| {
                    if let Some(w) = weak.upgrade() {
                        w.ring(name, "Time is up!", None, now().to_unix());
                    }
                }
            });

            let stack = adw::ViewStack::new();
            stack.add_titled_with_icon(&worlds.page, Some("world"), "World", "find-location-symbolic");
            stack.add_titled_with_icon(&alarms.page, Some("alarms"), "Alarms", "alarm-symbolic");
            stack.add_titled_with_icon(&stopwatch.page, Some("stopwatch"), "Stopwatch", "preferences-system-time-symbolic");
            stack.add_titled_with_icon(&timers.page, Some("timer"), "Timer", "document-open-recent-symbolic");

            let add = ui::icon_button("list-add-symbolic", "Add");
            add.set_action_name(Some("win.new"));
            let menu = gio::Menu::new();
            menu.append(Some("_Widget Settings"), Some("app.widget-settings"));
            menu.append(Some("_About Clock"), Some("app.about"));
            menu.append(Some("_Quit"), Some("app.quit"));
            let switcher = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
            let header = adw::HeaderBar::new();
            header.set_title_widget(Some(&switcher));
            header.pack_start(&add);
            header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).tooltip_text("Main Menu").primary(true).build());
            let bottom = adw::ViewSwitcherBar::builder().stack(&stack).build();
            let view = adw::ToolbarView::new();
            view.add_top_bar(&header);
            view.add_bottom_bar(&bottom);
            view.set_content(Some(&stack));

            let ring_title = gtk::Label::builder().wrap(true).justify(gtk::Justification::Center).build();
            ring_title.add_css_class("title-1");
            let ring_detail = gtk::Label::new(None);
            ring_detail.add_css_class("ring-time");
            let pill = |label: &str, class: &str| {
                let b = gtk::Button::with_label(label);
                b.add_css_class("pill");
                if !class.is_empty() {
                    b.add_css_class(class);
                }
                b
            };
            let (ring_stop, ring_snooze) = (pill("Stop", "destructive-action"), pill("Snooze", ""));
            let buttons = gtk::Box::builder().spacing(18).halign(gtk::Align::Center).margin_top(24).build();
            buttons.append(&ring_snooze);
            buttons.append(&ring_stop);
            let ring = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).valign(gtk::Align::Center).margin_start(24).margin_end(24).build();
            let bell = gtk::Image::builder().icon_name("alarm-symbolic").pixel_size(96).build();
            bell.add_css_class("ring-icon");
            ring.append(&bell);
            ring.append(&ring_detail);
            ring.append(&ring_title);
            ring.append(&buttons);
            let handle = gtk::WindowHandle::builder().child(&ring).build();

            let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
            pages.add_named(&view, Some("clock"));
            pages.add_named(&handle, Some("ring"));
            toasts.set_child(Some(&pages));
            let window = adw::ApplicationWindow::builder().application(app).title("Clock").default_width(720).default_height(600).width_request(340).height_request(400).content(&toasts).build();
            // narrow: the switcher moves to the bottom
            let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, 600.0, adw::LengthUnit::Sp));
            bp.add_setter(&header, "title-widget", Some(&None::<gtk::Widget>.to_value()));
            bp.add_setter(&bottom, "reveal", Some(&true.to_value()));
            window.add_breakpoint(bp);

            let this = weak.clone();
            let new = ui::action(app, &window, "win", "new", &[], move || {
                if let Some(w) = this.upgrade() {
                    match w.stack.visible_child_name().as_deref() {
                        Some("world") => w.worlds.add(),
                        Some("alarms") => w.alarms.add(),
                        _ => {}
                    }
                }
            });
            let update = move |s: &adw::ViewStack| {
                let can = matches!(s.visible_child_name().as_deref(), Some("world" | "alarms"));
                new.set_enabled(can);
                add.set_visible(can);
            };
            stack.connect_visible_child_name_notify(update);

            Window { window, stack, worlds, alarms, stopwatch, timers, ring_stop, ring_snooze, pages, ring_title, ring_detail, ringing: RefCell::default(), toasts: toasts.clone(), ticking: Cell::new(true) }
        });

        // the buttons of the notification
        for (name, snooze) in [("ring-stop", false), ("ring-snooze", true)] {
            let weak = Rc::downgrade(&w);
            ui::action(app, app, "app", name, &[], move || {
                if let Some(w) = weak.upgrade() {
                    w.answer(snooze);
                }
            });
        }
        for (button, snooze) in [(&w.ring_stop, false), (&w.ring_snooze, true)] {
            let weak = Rc::downgrade(&w);
            button.connect_clicked(move |_| {
                if let Some(w) = weak.upgrade() {
                    w.answer(snooze);
                }
            });
        }
        for m in w.alarms.take_missed(now().to_unix()) {
            w.toasts.add_toast(adw::Toast::new(&glib::markup_escape_text(&format!("Missed alarm: {m}"))));
        }

        // closing with an alarm or a timer set only hides the window
        let weak = Rc::downgrade(&w);
        w.window.connect_close_request(move |win| match weak.upgrade() {
            Some(w) if w.needed() => {
                win.set_visible(false);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
        let keep = RefCell::new(Some(w.clone()));
        w.window.connect_destroy(move |_| {
            if let Some(w) = keep.take() {
                w.ticking.set(false);
                w.ringing.take();
            }
        });
        let weak = Rc::downgrade(&w);
        glib::timeout_add_local(Duration::from_millis(250), move || match weak.upgrade().filter(|w| w.ticking.get()) {
            Some(w) => {
                w.tick(now().to_unix());
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        w
    }

    /// Something is waiting to ring.
    fn needed(&self) -> bool {
        self.alarms.any_set() || self.timers.any_running() || !self.ringing.borrow().is_empty()
    }

    pub fn tick(&self, unix: i64) {
        self.worlds.tick();
        self.timers.tick();
        for a in self.alarms.due(unix) {
            let name = if a.name.is_empty() { "Alarm".to_string() } else { a.name.clone() };
            self.ring(&name, &self.alarms.time_label(&a), Some(a.id), unix);
        }
        let late = self.ringing.borrow().first().is_some_and(|r| unix - r.since > RING_SECONDS);
        if late {
            let title = self.ringing.borrow()[0].title.clone();
            self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(&format!("Missed: {title}"))).timeout(0).build());
            self.answer(false);
        }
        if !self.window.is_visible() && !self.needed() {
            self.window.destroy();
        }
    }

    pub fn ring(&self, title: &str, detail: &str, alarm: Option<u64>, since: i64) {
        if let Some(app) = self.window.application() {
            let n = gio::Notification::new(title);
            n.set_body(Some(detail));
            n.set_priority(gio::NotificationPriority::Urgent);
            if alarm.is_some() {
                n.add_button("Snooze", "app.ring-snooze");
            }
            n.add_button("Stop", "app.ring-stop");
            app.send_notification(Some("ring"), &n);
        }
        // one at a time; the next waits its turn
        self.ringing.borrow_mut().push(Ringing { title: title.into(), detail: detail.into(), alarm, since, _bell: Bell::ring() });
        self.show_ringing();
        self.window.present();
    }

    pub fn is_ringing(&self) -> bool {
        self.pages.visible_child_name().as_deref() == Some("ring")
    }

    fn show_ringing(&self) {
        match self.ringing.borrow().first() {
            Some(r) => {
                self.ring_title.set_label(&r.title);
                self.ring_detail.set_label(&r.detail);
                self.ring_snooze.set_visible(r.alarm.is_some());
                self.pages.set_visible_child_name("ring");
                self.ring_stop.grab_focus();
            }
            None => self.pages.set_visible_child_name("clock"),
        }
    }

    fn answer(&self, snooze: bool) {
        if self.ringing.borrow().is_empty() {
            return;
        }
        let r = self.ringing.borrow_mut().remove(0);
        if let (true, Some(id)) = (snooze, r.alarm) {
            self.alarms.snooze(id, now().to_unix() + SNOOZE_SECONDS);
        }
        if let Some(app) = self.window.application().filter(|_| self.ringing.borrow().is_empty()) {
            app.withdraw_notification("ring");
        }
        self.show_ringing();
    }
}

/// A page whose content keeps a readable width.
pub fn page(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::builder().maximum_size(560).child(child).margin_top(18).margin_bottom(18).margin_start(12).margin_end(12).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build()
}

pub fn boxed_list() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}
