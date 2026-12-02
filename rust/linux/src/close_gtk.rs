use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk::prelude::*;
use opentranslate_core::Core;
use opentranslate_core::types::settings::{CloseBehavior, SettingsPatch};
use serde_json::json;

use crate::a11y;
use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::copy;

use super::{ChoiceCallback, CloseActions, CloseChoice, SettleCallback};

const SETTINGS_WRITE_GRACE: Duration = Duration::from_secs(2);

struct PendingClose {
    dialog: Option<gtk::MessageDialog>,
    callback: Option<ChoiceCallback>,
}

struct Settled {
    on_settle: RefCell<Option<SettleCallback>>,
}

impl Settled {
    fn new(on_settled: SettleCallback) -> Rc<Self> {
        Rc::new(Self {
            on_settle: RefCell::new(Some(on_settled)),
        })
    }

    fn settle(&self) {
        let taken = {
            let mut slot = self.on_settle.borrow_mut();
            slot.take()
        };
        if let Some(on_settle) = taken {
            on_settle();
        }
    }
}

pub struct GtkCloseActions {
    main: Rc<TranslatorApp>,
    application: libadwaita::Application,
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
    pending: Rc<RefCell<PendingClose>>,
}

impl GtkCloseActions {
    #[must_use]
    pub fn new(
        main: Rc<TranslatorApp>,
        application: libadwaita::Application,
        core: Arc<Core>,
        bridge: Rc<AsyncBridge>,
    ) -> Rc<Self> {
        Rc::new(Self {
            main,
            application,
            core,
            bridge,
            pending: Rc::new(RefCell::new(PendingClose {
                dialog: None,
                callback: None,
            })),
        })
    }

    fn show_dialog(&self, on_choice: ChoiceCallback) {
        let dialog = a11y::named_message_dialog(copy::CLOSE_TITLE);
        dialog.set_transient_for(Some(&self.main.widgets.window));
        dialog.set_modal(true);
        dialog.set_text(Some(copy::CLOSE_TITLE));
        dialog.set_secondary_text(Some(copy::CLOSE_BODY));
        let remember = a11y::named_check_button(copy::CLOSE_REMEMBER, copy::CLOSE_REMEMBER);
        if let Ok(area) = dialog.message_area().downcast::<gtk::Box>() {
            area.append(&remember);
        }
        let hide = a11y::named_button(copy::CLOSE_HIDE_LABEL, copy::CLOSE_HIDE_ACCESSIBLE);
        dialog.add_action_widget(&hide, gtk::ResponseType::Accept);
        let quit = a11y::named_button(copy::CLOSE_QUIT_LABEL, copy::CLOSE_QUIT_ACCESSIBLE);
        dialog.add_action_widget(&quit, gtk::ResponseType::Yes);
        *self.pending.borrow_mut() = PendingClose {
            dialog: Some(dialog.clone()),
            callback: Some(on_choice),
        };
        let pending = Rc::clone(&self.pending);
        let dialog_handle = dialog.clone();
        dialog.connect_response(move |_dialog, response| {
            let remember_choice = remember.is_active();
            let taken_callback = {
                let mut slot = pending.borrow_mut();
                slot.dialog = None;
                slot.callback.take()
            };
            dialog_handle.destroy();
            if let Some(mut callback) = taken_callback {
                callback(response_choice(response), remember_choice);
            }
        });
        dialog.show();
    }
}

fn response_choice(response: gtk::ResponseType) -> CloseChoice {
    match response {
        gtk::ResponseType::Accept => CloseChoice::Hide,
        gtk::ResponseType::Yes => CloseChoice::Quit,
        _ => CloseChoice::Cancel,
    }
}

impl CloseActions for GtkCloseActions {
    fn hide_main_window(&self) {
        self.main.widgets.window.set_visible(false);
    }

    fn quit_app(&self) {
        self.application.quit();
    }

    fn present_choices(&self, on_choice: ChoiceCallback) {
        let existing = self.pending.borrow().dialog.clone();
        match existing {
            Some(dialog) => {
                self.pending.borrow_mut().callback = Some(on_choice);
                dialog.present();
            }
            None => self.show_dialog(on_choice),
        }
    }

    fn persist_close_behavior(&self, behavior: CloseBehavior, on_settled: SettleCallback) {
        let settled = Settled::new(on_settled);
        let value = match serde_json::to_value(behavior) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("close behavior persistence failed: {error}");
                settled.settle();
                return;
            }
        };
        let patch = SettingsPatch {
            app: Some(json!({ "closeBehavior": value })),
            providers: None,
        };
        let core = Arc::clone(&self.core);
        let main = Rc::clone(&self.main);
        let settled_for_write = Rc::clone(&settled);
        self.bridge.submit(
            async move { core.settings_update(&patch) },
            move |outcome| {
                if let Err(error) = outcome {
                    main.notify_failure(&error.parts().message);
                }
                settled_for_write.settle();
            },
        );
        let settled_for_grace = Rc::clone(&settled);
        glib::timeout_add_local_once(SETTINGS_WRITE_GRACE, move || {
            settled_for_grace.settle();
        });
    }
}
