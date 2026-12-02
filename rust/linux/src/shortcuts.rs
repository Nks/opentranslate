use std::rc::Rc;

use gtk::prelude::*;

pub type Handler = Rc<dyn Fn()>;

#[derive(Default)]
pub struct Shortcuts {
    quit: Option<Handler>,
    close: Option<Handler>,
    search: Option<Handler>,
    settings: Option<Handler>,
}

impl Shortcuts {
    #[must_use]
    pub fn with_quit(mut self, handler: Handler) -> Self {
        self.quit = Some(handler);
        self
    }

    #[must_use]
    pub fn with_close(mut self, handler: Handler) -> Self {
        self.close = Some(handler);
        self
    }

    #[must_use]
    pub fn with_search(mut self, handler: Handler) -> Self {
        self.search = Some(handler);
        self
    }

    #[must_use]
    pub fn with_settings(mut self, handler: Handler) -> Self {
        self.settings = Some(handler);
        self
    }

    pub fn install(self, widget: &impl IsA<gtk::Widget>) {
        let controller = gtk::EventControllerKey::new();
        let quit = self.quit;
        let close = self.close;
        let search = self.search;
        let settings = self.settings;
        controller.connect_key_pressed(move |_controller, key, _keycode, state| {
            if !is_primary(state) {
                return glib::Propagation::Proceed;
            }
            let handler = match key {
                gtk::gdk::Key::q => quit.as_ref(),
                gtk::gdk::Key::w => close.as_ref(),
                gtk::gdk::Key::f => search.as_ref(),
                gtk::gdk::Key::comma => settings.as_ref(),
                _ => None,
            };
            match handler {
                Some(handler) => {
                    handler();
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        widget.add_controller(controller);
    }
}

#[must_use]
pub fn quit_handler(window: &impl IsA<gtk::Window>) -> Handler {
    let window = window.as_ref().clone();
    Rc::new(move || {
        if let Some(application) = window.application() {
            application.quit();
        }
    })
}

fn is_primary(state: gtk::gdk::ModifierType) -> bool {
    state.contains(gtk::gdk::ModifierType::CONTROL_MASK)
}

#[cfg(test)]
mod tests {
    use super::is_primary;
    use gtk::gdk::ModifierType;

    #[test]
    fn control_opens_the_gnome_standard_window_shortcuts() {
        assert!(is_primary(ModifierType::CONTROL_MASK));
        assert!(is_primary(
            ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK
        ));
    }

    #[test]
    fn super_is_left_to_gnome_shell() {
        assert!(!is_primary(ModifierType::SUPER_MASK));
        assert!(!is_primary(
            ModifierType::SUPER_MASK | ModifierType::SHIFT_MASK
        ));
        assert!(!is_primary(ModifierType::empty()));
    }
}
