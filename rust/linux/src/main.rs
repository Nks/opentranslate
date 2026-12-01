mod a11y;
mod actions;
mod app;
mod bridge;
mod build;
mod controller;
mod copy;
mod deps;
mod model;
mod picker;
mod render;
mod settings;
mod status_bar;
mod widgets;

fn main() -> glib::ExitCode {
    app::run()
}
