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
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let quit = self.quit;
        let close = self.close;
        let search = self.search;
        let settings = self.settings;
        controller.connect_key_pressed(move |_controller, key, _keycode, state| {
            let handler = match slot_for(state, key) {
                Some(Slot::Quit) => quit.as_ref(),
                Some(Slot::Close) => close.as_ref(),
                Some(Slot::Search) => search.as_ref(),
                Some(Slot::Settings) => settings.as_ref(),
                None => None,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slot {
    Quit,
    Close,
    Search,
    Settings,
}

#[must_use]
fn slot_for(state: gtk::gdk::ModifierType, key: gtk::gdk::Key) -> Option<Slot> {
    if !is_primary(state) {
        return None;
    }
    match key.to_lower() {
        gtk::gdk::Key::q => Some(Slot::Quit),
        gtk::gdk::Key::w => Some(Slot::Close),
        gtk::gdk::Key::f => Some(Slot::Search),
        gtk::gdk::Key::comma => Some(Slot::Settings),
        _ => None,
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
        && !state.intersects(chord_blocking_modifiers())
}

fn chord_blocking_modifiers() -> gtk::gdk::ModifierType {
    gtk::gdk::ModifierType::SHIFT_MASK
        | gtk::gdk::ModifierType::ALT_MASK
        | gtk::gdk::ModifierType::SUPER_MASK
        | gtk::gdk::ModifierType::META_MASK
        | gtk::gdk::ModifierType::HYPER_MASK
}

#[cfg(test)]
mod tests {
    use super::{Slot, is_primary, slot_for};
    use gtk::gdk::{Key, ModifierType};

    const X_MOD2_NUM_LOCK: u32 = 16;

    #[test]
    fn control_opens_the_gnome_standard_window_shortcuts() {
        assert!(is_primary(ModifierType::CONTROL_MASK));
        assert!(!is_primary(
            ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK
        ));
    }

    #[test]
    fn control_locks_neither_open_nor_block_a_window_shortcut() {
        assert!(is_primary(
            ModifierType::CONTROL_MASK | ModifierType::LOCK_MASK
        ));
        assert!(is_primary(
            ModifierType::CONTROL_MASK | ModifierType::from_bits_retain(X_MOD2_NUM_LOCK)
        ));
    }

    #[test]
    fn shift_alt_super_meta_and_hyper_take_their_chords_to_the_app() {
        assert_eq!(
            slot_for(
                ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK,
                Key::q
            ),
            None,
            "Ctrl+Shift+Q is not the quit accelerator; Electron's CommandOrControl+Q matches Ctrl alone"
        );
        assert!(!is_primary(
            ModifierType::CONTROL_MASK | ModifierType::SUPER_MASK
        ));
        assert!(!is_primary(
            ModifierType::CONTROL_MASK | ModifierType::META_MASK
        ));
        assert!(!is_primary(
            ModifierType::CONTROL_MASK | ModifierType::HYPER_MASK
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

    #[test]
    fn alt_with_control_is_not_a_window_accelerator() {
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK | ModifierType::ALT_MASK, Key::w),
            None,
            "Ctrl+Alt+W stays with the app or Shell, as Ctrl+W in Electron takes only the bare Ctrl"
        );
    }

    #[test]
    fn letters_match_their_caps_lock_forms() {
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK, Key::W),
            Some(Slot::Close)
        );
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK, Key::Q),
            Some(Slot::Quit)
        );
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK | ModifierType::LOCK_MASK, Key::F),
            Some(Slot::Search)
        );
        assert_eq!(
            slot_for(
                ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK,
                Key::F
            ),
            None,
            "the uppercase Shift form of a letter is not a Caps Lock form of its chord"
        );
    }

    #[test]
    fn bare_control_combos_match_their_slots() {
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK, Key::w),
            Some(Slot::Close)
        );
        assert_eq!(
            slot_for(ModifierType::CONTROL_MASK, Key::comma),
            Some(Slot::Settings)
        );
        assert_eq!(slot_for(ModifierType::CONTROL_MASK, Key::space), None);
    }
}
