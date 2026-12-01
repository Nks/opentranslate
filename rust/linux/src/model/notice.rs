use libadwaita::Toast;

#[must_use]
pub fn failure_toast(message: &str) -> Toast {
    Toast::new(message)
}
