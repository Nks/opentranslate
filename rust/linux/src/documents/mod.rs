mod build;
mod controller;
mod copy;
mod flow;
mod port;
mod render;
mod reveal;
mod sections;
mod state;
mod widgets;
mod wiring;

#[cfg(test)]
mod smoke;
#[cfg(test)]
mod smoke_a11y_lifetime;
#[cfg(test)]
mod smoke_a11y_names;
#[cfg(test)]
pub(crate) mod smoke_a11y_nodes;
#[cfg(test)]
mod smoke_a11y_shots;
#[cfg(test)]
mod smoke_return_rows;
#[cfg(test)]
mod test_support;

pub use controller::DocumentsWindow;
pub use reveal::GioFolderRevealer;
