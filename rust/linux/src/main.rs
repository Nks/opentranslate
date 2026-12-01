mod a11y;
mod actions;
mod app;
mod bridge;
mod build;
mod controller;
mod copy;
mod deps;
mod documents;
mod history;
mod model;
mod picker;
mod provider;
mod render;
mod settings;
mod status_bar;
mod widgets;

fn main() -> glib::ExitCode {
    app::run()
}
