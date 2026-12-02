mod a11y;
mod actions;
mod app;
mod bridge;
mod build;
#[cfg(test)]
mod capture;
mod close;
mod controller;
#[cfg(test)]
mod controller_smoke;
mod copy;
mod deps;
mod documents;
mod history;
mod model;
mod picker;
mod provider;
mod quick_translate;
mod render;
mod settings;
mod shortcuts;
#[cfg(test)]
mod shotdata;
#[cfg(test)]
mod shots;
mod status_bar;
mod tray;
mod widgets;
mod windows;

fn main() -> glib::ExitCode {
    app::run()
}
