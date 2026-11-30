use gtk::gio::prelude::*;
use gtk::prelude::*;
use libadwaita as adw;

fn show_window(app: &adw::Application) {
    let window = adw::ApplicationWindow::new(app);
    window.set_title(Some("OpenTranslate Desktop"));
    window.present();
}

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::new(
        Some("com.opentranslate.desktop"),
        gtk::gio::ApplicationFlags::empty(),
    );
    app.connect_activate(show_window);
    app.run()
}
