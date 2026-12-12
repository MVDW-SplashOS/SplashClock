use splash_clock::{gui, ui, APP_ID};
use gtk::prelude::*;

fn main() -> gtk::glib::ExitCode {
    // the service that starts Clock for an alarm
    if std::env::args().nth(1).as_deref() == Some("--alarms") {
        return splash_clock::wait::serve();
    }
    let app = ui::application(APP_ID, Default::default());
    app.connect_startup(gui::startup);
    app.connect_activate(gui::activate);
    app.run()
}
