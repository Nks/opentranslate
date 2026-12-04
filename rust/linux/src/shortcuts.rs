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
    window.add_action(&stateless_action("close", window_close_handler(window)));
    window.add_action(&stateless_action("preferences", on_preferences));
}

pub(crate) fn install_history_window_shortcuts(window: &gtk::ApplicationWindow, on_find: Handler) {
    let (group, _close) = build_window_actions(window_close_handler(window), Some(on_find));
    window.insert_action_group("win", Some(&group));
}

pub(crate) fn install_documents_window_shortcuts(window: &gtk::ApplicationWindow) {
    let (group, _close) = build_window_actions(window_close_handler(window), None);
    window.insert_action_group("win", Some(&group));
}

#[must_use]
pub(crate) fn install_settings_window_shortcuts(
    window: &libadwaita::PreferencesWindow,
) -> gio::SimpleAction {
    let (group, close) = build_window_actions(window_close_handler(window), None);
    window.insert_action_group("win", Some(&group));
    close
}

#[must_use]
fn build_window_actions(
    on_close: Handler,
    on_find: Option<Handler>,
) -> (gio::SimpleActionGroup, gio::SimpleAction) {
    let group = gio::SimpleActionGroup::new();
    let close = stateless_action("close", on_close);
    group.add_action(&close);
    if let Some(on_find) = on_find {
        group.add_action(&stateless_action("find", on_find));
    }
    (group, close)
}

#[must_use]
fn stateless_action(name: &str, handler: Handler) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_action, _parameter| handler());
    action
}

#[must_use]
fn window_close_handler(window: &impl IsA<gtk::Window>) -> Handler {
    let weak_window = window.downgrade();
    Rc::new(move || {
        if let Some(window) = weak_window.upgrade() {
            window.close();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{
        CLOSE_ACCEL, FIND_ACCEL, Handler, PREFERENCES_ACCEL, QUIT_ACCEL, build_window_actions,
        install_application_shortcuts, stateless_action,
    };
    use gtk::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn unit_application() -> libadwaita::Application {
        libadwaita::Application::new(
            Some("com.opentranslate.desktop.unit.window.shortcuts"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        )
    }

    fn action_name(action: &impl IsA<gtk::gio::Action>) -> String {
        action.name().to_string()
    }

    fn fired_flag() -> (Rc<Cell<bool>>, Handler) {
        let fired = Rc::new(Cell::new(false));
        let fired_from_handler = Rc::clone(&fired);
        (fired, Rc::new(move || fired_from_handler.set(true)))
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
    fn the_history_actions_group_carries_close_and_find() {
        let (close_fired, on_close) = fired_flag();
        let (find_fired, on_find) = fired_flag();
        let (group, close) = build_window_actions(on_close, Some(on_find));
        assert_eq!(close.name(), "close");
        assert_eq!(
            group.lookup_action("close").as_ref().map(action_name),
            Some("close".to_owned())
        );
        assert_eq!(
            group.lookup_action("find").as_ref().map(action_name),
            Some("find".to_owned())
        );
        group
            .lookup_action("close")
            .expect("the close action")
            .activate(None);
        assert!(close_fired.get());
        group
            .lookup_action("find")
            .expect("the find action")
            .activate(None);
        assert!(find_fired.get());
    }

    #[test]
    fn the_documents_actions_group_carries_only_close() {
        let (close_fired, on_close) = fired_flag();
        let (group, _close) = build_window_actions(on_close, None);
        assert_eq!(
            group.lookup_action("close").as_ref().map(action_name),
            Some("close".to_owned())
        );
        assert!(group.lookup_action("find").is_none());
        assert!(group.lookup_action("preferences").is_none());
        group
            .lookup_action("close")
            .expect("the close action")
            .activate(None);
        assert!(close_fired.get());
    }

    #[test]
    fn the_settings_close_action_reaches_its_handler_through_the_returned_handle() {
        let (close_fired, on_close) = fired_flag();
        let (group, close) = build_window_actions(on_close, None);
        assert_eq!(close.name(), "close");
        assert!(group.lookup_action("find").is_none());
        close.activate(None);
        assert!(close_fired.get());
    }
}
