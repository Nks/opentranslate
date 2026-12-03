mod a11y;
mod actions;
mod app;
#[cfg(test)]
mod atspi_reader;
#[cfg(test)]
mod atspi_visible;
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
mod provider_switch;
mod quick_translate;
mod render;
mod settings;
mod shortcuts;
#[cfg(test)]
mod shotdata;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod smoke_bus;
#[cfg(test)]
mod smoke_main_close;
#[cfg(test)]
mod smoke_press;
#[cfg(test)]
mod smoke_support;
mod status_bar;
mod tray;
mod widgets;
mod windows;

fn main() -> glib::ExitCode {
    app::run()
}
