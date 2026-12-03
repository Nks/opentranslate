mod about;
mod advanced;
mod build;
mod controller;
pub(crate) mod copy;
mod flow;
mod flow_providers;
mod flow_shortcuts;
mod form;
mod pages;
mod pages_wiring;
mod ports;
mod recorder;
mod render;
mod reset;
mod serial;
mod shortcuts;
mod slices;
mod state;
mod view;
mod widgets;
mod wiring;

#[cfg(test)]
#[path = "core_port_tests.rs"]
mod core_port_tests;
#[cfg(test)]
mod reset_smoke;
#[cfg(test)]
mod smoke;
#[cfg(test)]
pub(crate) mod smoke_endpoint;
#[cfg(test)]
mod smoke_field_visibility;
#[cfg(test)]
mod smoke_names;
#[cfg(test)]
mod smoke_recorder_press;
#[cfg(test)]
mod smoke_reset_edits;
#[cfg(test)]
mod smoke_return_rows;
#[cfg(test)]
mod smoke_rows;
#[cfg(test)]
mod smoke_translate_rows;
#[cfg(test)]
mod test_ports;
#[cfg(test)]
mod test_support;

pub use controller::SettingsWindow;
pub(crate) use ports::SavedChange;
