use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::gio;
use gtk::prelude::*;

pub type Handler = Rc<dyn Fn()>;

const QUIT_ACCEL: &str = "<Control>q";
const CLOSE_ACCEL: &str = "<Control>w";
const FIND_ACCEL: &str = "<Control>f";
const PREFERENCES_ACCEL: &str = "<Control>comma";

const APPLICATION_ACTION_ACCELS: &[(&str, &str)] = &[("app.quit", QUIT_ACCEL)];

const WINDOW_ACTION_ACCELS: &[(&str, &str)] = &[
    ("win.close", CLOSE_ACCEL),
    ("win.find", FIND_ACCEL),
    ("win.preferences", PREFERENCES_ACCEL),
];

#[must_use]
pub(crate) fn install_application_shortcuts(
    application: &libadwaita::Application,
    quitting: &Arc<AtomicBool>,
) -> gio::SimpleAction {
    let application_for_quit = application.clone();
    let quitting = Arc::clone(quitting);
    let quit_action = stateless_action(
        "quit",
        Rc::new(move || {
            quitting.store(true, Ordering::SeqCst);
            application_for_quit.quit();
        }),
    );
    application.add_action(&quit_action);
    for (action, accel) in APPLICATION_ACTION_ACCELS
        .iter()
        .chain(WINDOW_ACTION_ACCELS.iter())
    {
        application.set_accels_for_action(action, &[*accel]);
    }
    quit_action
}

pub(crate) fn install_main_window_shortcuts(
    window: &gtk::ApplicationWindow,
    on_preferences: Handler,
) {
    window.add_action(&close_action(window));
    window.add_action(&stateless_action("preferences", on_preferences));
}

pub(crate) fn install_history_window_shortcuts(window: &gtk::ApplicationWindow, on_find: Handler) {
    window.add_action(&close_action(window));
    window.add_action(&stateless_action("find", on_find));
}

pub(crate) fn install_documents_window_shortcuts(window: &gtk::ApplicationWindow) {
    window.add_action(&close_action(window));
}

#[must_use]
pub(crate) fn install_settings_window_shortcuts(
    window: &libadwaita::PreferencesWindow,
) -> gio::SimpleAction {
    let close = close_action(window);
    let actions = gio::SimpleActionGroup::new();
    actions.add_action(&close);
    window.insert_action_group("win", Some(&actions));
    close
}

#[must_use]
fn stateless_action(name: &str, handler: Handler) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_action, _parameter| handler());
    action
}

#[must_use]
fn close_action(window: &impl IsA<gtk::Window>) -> gio::SimpleAction {
    let weak_window = window.downgrade();
    stateless_action(
        "close",
        Rc::new(move || {
            if let Some(window) = weak_window.upgrade() {
                window.close();
            }
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::{
        CLOSE_ACCEL, FIND_ACCEL, PREFERENCES_ACCEL, QUIT_ACCEL, install_application_shortcuts,
        install_documents_window_shortcuts, install_history_window_shortcuts,
        install_settings_window_shortcuts, stateless_action,
    };
    use gtk::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";

    fn unit_application() -> libadwaita::Application {
        libadwaita::Application::new(
            Some("com.opentranslate.desktop.unit.window.shortcuts"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        )
    }

    fn action_name(action: &impl IsA<gtk::gio::Action>) -> String {
        action.name().to_string()
    }

    fn display_ready() -> bool {
        if std::env::var(SMOKE_ENV).is_err() || gtk::is_initialized() {
            return false;
        }
        libadwaita::init().is_ok()
    }

    fn action_names(application: &libadwaita::Application, accel: &str) -> Vec<String> {
        application
            .actions_for_accel(accel)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn accelled_actions(application: &libadwaita::Application) -> Vec<String> {
        let mut names: Vec<String> = application
            .list_action_descriptions()
            .iter()
            .map(ToString::to_string)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_gnome_hig_accels_reach_the_named_actions() {
        let application = unit_application();
        let quitting = Arc::new(AtomicBool::new(false));
        let _quit_action = install_application_shortcuts(&application, &quitting);
        assert_eq!(action_names(&application, QUIT_ACCEL), ["app.quit"]);
        assert_eq!(action_names(&application, CLOSE_ACCEL), ["win.close"]);
        assert_eq!(action_names(&application, FIND_ACCEL), ["win.find"]);
        assert_eq!(
            action_names(&application, PREFERENCES_ACCEL),
            ["win.preferences"]
        );
        assert_eq!(
            accelled_actions(&application),
            ["app.quit", "win.close", "win.find", "win.preferences"]
        );
    }

    #[test]
    fn activating_the_quit_action_marks_the_app_quitting() {
        let application = unit_application();
        let quitting = Arc::new(AtomicBool::new(false));
        let quit_action = install_application_shortcuts(&application, &quitting);
        assert_eq!(quit_action.name(), "quit");
        assert!(application.lookup_action("quit").is_some());
        quit_action.activate(None);
        assert!(quitting.load(Ordering::SeqCst));
    }

    #[test]
    fn a_stateless_action_runs_its_handler_when_activated() {
        let fired = Rc::new(Cell::new(false));
        let fired_from_handler = Rc::clone(&fired);
        let action = stateless_action("find", Rc::new(move || fired_from_handler.set(true)));
        action.activate(None);
        assert!(fired.get());
    }

    #[test]
    fn the_history_window_registers_close_and_find_by_name() {
        if !display_ready() {
            return;
        }
        let application = unit_application();
        let window = gtk::ApplicationWindow::new(&application);
        install_history_window_shortcuts(&window, Rc::new(|| {}));
        assert_eq!(
            window.lookup_action("close").as_ref().map(action_name),
            Some("close".to_owned())
        );
        assert_eq!(
            window.lookup_action("find").as_ref().map(action_name),
            Some("find".to_owned())
        );
    }

    #[test]
    fn the_documents_window_registers_only_close_by_name() {
        if !display_ready() {
            return;
        }
        let application = unit_application();
        let window = gtk::ApplicationWindow::new(&application);
        install_documents_window_shortcuts(&window);
        assert_eq!(
            window.lookup_action("close").as_ref().map(action_name),
            Some("close".to_owned())
        );
        assert!(window.lookup_action("find").is_none());
        assert!(window.lookup_action("preferences").is_none());
    }

    #[test]
    fn the_settings_window_answers_win_close_by_name() {
        if !display_ready() {
            return;
        }
        let window = libadwaita::PreferencesWindow::new();
        let close = install_settings_window_shortcuts(&window);
        assert_eq!(close.name(), "close");
        assert!(window.activate_action("win.not_installed", None).is_err());
        assert!(window.activate_action("win.close", None).is_ok());
    }
}
