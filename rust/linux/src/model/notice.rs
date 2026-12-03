use libadwaita::Toast;

use crate::copy;

#[must_use]
pub fn failure_toast(message: &str) -> Toast {
    Toast::new(message)
}

#[must_use]
pub fn copied_toast() -> Toast {
    Toast::new(copy::COPIED_LABEL)
}
