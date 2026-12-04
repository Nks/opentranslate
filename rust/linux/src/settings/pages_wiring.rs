use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;

use super::controller::SettingsWindow;
use super::flow::SettingsSession;
use super::pages::build_reset_dialog;
use super::recorder::{RecorderKeyInput, RecorderOutcome};
use super::reset::ResetEffect;

pub(super) fn wire_shortcuts(window: &Rc<SettingsWindow>) {
    let recorder_window = Rc::clone(window);
    window
        .widgets
        .shortcuts
        .recorder_button
        .connect_clicked(move |_| {
            recorder_window.recorder.borrow_mut().toggle();
            recorder_window.render();
        });
    let cancel_window = Rc::clone(window);
    window
        .widgets
        .shortcuts
        .cancel_button
        .connect_clicked(move |_| {
            cancel_window.recorder.borrow_mut().cancel();
            cancel_window.render();
        });
    let clear_window = Rc::clone(window);
    window
        .widgets
        .shortcuts
        .clear_button
        .connect_clicked(move |_| {
            clear_window.session.change_shortcut("");
            clear_window.render();
        });
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    window
        .widgets
        .shortcuts
        .enabled_switch
        .connect_state_set(move |_switch, desired| {
            shortcuts_state_set(&syncing, &session, desired)
        });
}

pub(super) fn wire_advanced(window: &Rc<SettingsWindow>) {
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    let spin = window.widgets.advanced.timeout_spin.clone();
    window
        .widgets
        .advanced
        .timeout_spin
        .connect_value_changed(move |_| {
            timeout_value_changed(&syncing, &session, spin.value());
        });
    let reset_window = Rc::clone(window);
    window
        .widgets
        .advanced
        .reset_button
        .connect_clicked(move |_| open_reset_dialog(&reset_window));
}

fn shortcuts_state_set(
    syncing: &Cell<bool>,
    session: &Rc<SettingsSession>,
    desired: bool,
) -> glib::Propagation {
    if syncing.get() {
        return glib::Propagation::Proceed;
    }
    session.change_shortcut_enabled(desired);
    glib::Propagation::Proceed
}

fn timeout_value_changed(syncing: &Cell<bool>, session: &Rc<SettingsSession>, value: f64) {
    if syncing.get() {
        return;
    }
    session.change_timeout(value);
}

#[must_use]
pub(super) fn build_key_controller(window: &Rc<SettingsWindow>) -> gtk::EventControllerKey {
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let watched = Rc::downgrade(window);
    controller.connect_key_pressed(move |_controller, key, _keycode, state| {
        let Some(window) = watched.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let input = recorder_input(key, state);
        let outcome = window.recorder.borrow_mut().handle_key(&input);
        let consumed = consumed_recorder_key(&outcome);
        match outcome {
            RecorderOutcome::Ignored => {}
            RecorderOutcome::Cancelled => window.render(),
            RecorderOutcome::Error(message) => {
                window.session.toast_message(&message);
            }
            RecorderOutcome::Committed(accelerator) => {
                window.recorder.borrow_mut().set_accelerator(&accelerator);
                window.session.change_shortcut(&accelerator);
                window.render();
            }
        }
        if consumed {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    controller
}

#[must_use]
fn consumed_recorder_key(outcome: &RecorderOutcome) -> bool {
    !matches!(outcome, RecorderOutcome::Ignored)
}

pub(crate) fn set_recording_enabled(
    recording: bool,
    quit_action: Option<&gtk::gio::SimpleAction>,
    close_action: Option<&gtk::gio::SimpleAction>,
) {
    for action in [quit_action, close_action].into_iter().flatten() {
        action.set_enabled(!recording);
    }
}

fn recorder_input(key: gtk::gdk::Key, state: gtk::gdk::ModifierType) -> RecorderKeyInput {
    RecorderKeyInput {
        name: key.name().map_or_else(String::new, |name| name.to_string()),
        unicode: key.to_unicode(),
        meta: state.contains(gtk::gdk::ModifierType::SUPER_MASK)
            || state.contains(gtk::gdk::ModifierType::META_MASK),
        ctrl: state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
        alt: state.contains(gtk::gdk::ModifierType::ALT_MASK),
        shift: state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
    }
}

fn open_reset_dialog(window: &Rc<SettingsWindow>) {
    if !window.reset_flow.borrow_mut().open_dialog() {
        return;
    }
    let (dialog, cancel) = build_reset_dialog(&window.widgets.window);
    let response_window = Rc::clone(window);
    let response_cancel = cancel.clone();
    let response_dialog = dialog.clone();
    dialog.connect_response(move |_dialog, response| {
        let confirmed = response == gtk::ResponseType::Ok;
        let effect = response_window
            .reset_flow
            .borrow_mut()
            .on_response(confirmed);
        apply_reset_effect(&response_window, &response_dialog, &response_cancel, effect);
    });
    let close_window = Rc::clone(window);
    let close_cancel = cancel.clone();
    let close_dialog = dialog.clone();
    dialog.connect_close_request(move |_dialog| {
        let effect = close_window.reset_flow.borrow_mut().on_close_request();
        apply_reset_effect(&close_window, &close_dialog, &close_cancel, effect);
        glib::Propagation::Stop
    });
    dialog.present();
    *window.reset_dialog.borrow_mut() = Some(dialog);
}

fn apply_reset_effect(
    window: &Rc<SettingsWindow>,
    dialog: &gtk::MessageDialog,
    cancel: &gtk::Button,
    effect: ResetEffect,
) {
    match effect {
        ResetEffect::BeginReset => {
            cancel.set_sensitive(false);
            dialog.set_deletable(false);
            let done_window = Rc::clone(window);
            let done_dialog = dialog.clone();
            let done_cancel = cancel.clone();
            window.session.reset_settings(move |success| {
                let done_effect = done_window.reset_flow.borrow_mut().on_completed(success);
                apply_reset_effect(&done_window, &done_dialog, &done_cancel, done_effect);
            });
        }
        ResetEffect::KeepOpen => {}
        ResetEffect::ReenableCancel => {
            cancel.set_sensitive(true);
            dialog.set_deletable(true);
        }
        ResetEffect::CloseDialog => close_reset_dialog(window, dialog),
    }
}

fn close_reset_dialog(window: &Rc<SettingsWindow>, dialog: &gtk::MessageDialog) {
    *window.reset_dialog.borrow_mut() = None;
    dialog.destroy();
}

#[cfg(test)]
#[path = "pages_wiring_tests.rs"]
mod tests;
