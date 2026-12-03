use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gtk::prelude::*;
use opentranslate_core::Core;
use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::history::HistoryListRequest;
use opentranslate_core::{Clock, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

use crate::deps::{SystemClock, UuidV4Source};

#[derive(Default)]
pub(crate) struct SmokeLog {
    problems: Mutex<Vec<String>>,
}

impl SmokeLog {
    pub(crate) fn check(&self, condition: bool, what: &str) {
        if !condition {
            self.problems
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(what.to_owned());
        }
    }

    pub(crate) fn problems(&self) -> Vec<String> {
        self.problems
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub(crate) fn smoke_data_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    PathBuf::from(format!(
        "/tmp/translator-smoke-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

pub(crate) fn build_core(log: &Rc<SmokeLog>, data_dir: &Path) -> Option<Arc<Core>> {
    if libadwaita::init().is_err() {
        log.check(false, "libadwaita init failed");
        return None;
    }
    if std::fs::create_dir_all(data_dir).is_err() {
        log.check(false, "smoke temp dir could not be created");
        return None;
    }
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let vault = SecretsVault::in_memory(data_dir, Arc::clone(&clock), None);
    let events: Arc<dyn CoreEvents> = Arc::new(NoopCoreEvents);
    match Core::new(CoreDeps {
        clock,
        ids: Arc::new(UuidV4Source::default()),
        data_dir: Arc::new(PathDataDir::new(data_dir)),
        vault,
        platform: SettingsPlatform::Linux,
        events,
        sleeper: Arc::new(TokioSleeper),
    }) {
        Ok(core) => Some(Arc::new(core)),
        Err(error) => {
            log.check(
                false,
                &format!("smoke core build failed: {}", error.category_id()),
            );
            None
        }
    }
}

pub(crate) fn history_count(core: &Core) -> Option<usize> {
    core.history_list(&HistoryListRequest::default())
        .ok()
        .map(|entries| entries.len())
}

pub(crate) fn translate_first_row(
    context: &glib::MainContext,
    log: &Rc<SmokeLog>,
    translator: &Rc<crate::controller::TranslatorApp>,
    core: &Arc<Core>,
    text: &str,
    expected: &str,
) -> bool {
    let step = Duration::from_secs(20);
    let ready = settle(context, step, || {
        let state = translator.state.borrow();
        state.can_translate() && !state.provider_loading
    });
    if !ready {
        log.check(false, "the provider session never became ready");
        return false;
    }
    translator.widgets.input.view.buffer().set_text(text);
    let translated = settle(context, step, || {
        let state = translator.state.borrow();
        state.translated_text == expected && !state.translate_loading
    });
    log.check(translated, "the typed text produced its translation");
    let stored = settle(context, step, || history_count(core) == Some(1));
    log.check(stored, "the one typed translation stored one history row");
    translated && stored
}

pub(crate) fn settle(
    context: &glib::MainContext,
    bound: Duration,
    condition: impl Fn() -> bool,
) -> bool {
    let deadline = Instant::now() + bound;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        pump_once(context);
    }
    condition()
}

pub(crate) fn pump_for(context: &glib::MainContext, span: Duration) {
    let deadline = Instant::now() + span;
    while Instant::now() < deadline {
        pump_once(context);
    }
}

fn pump_once(context: &glib::MainContext) {
    if context.pending() {
        let _ = context.iteration(false);
    } else {
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(crate) fn toast_present(window: &libadwaita::PreferencesWindow, text: &str) -> bool {
    widget_contains_label(&window.clone().upcast::<gtk::Widget>(), text)
}

fn widget_contains_label(widget: &gtk::Widget, text: &str) -> bool {
    if let Some(label) = widget.downcast_ref::<gtk::Label>()
        && label.text().as_str() == text
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(node) = child {
        if widget_contains_label(&node, text) {
            return true;
        }
        child = node.next_sibling();
    }
    false
}

pub(crate) fn toplevels_containing_text(text: &str) -> Vec<gtk::Widget> {
    gtk::Window::list_toplevels()
        .into_iter()
        .filter(|widget| widget_contains_text(widget, text))
        .collect()
}

pub(crate) fn toplevel_contains_text(text: &str) -> bool {
    !toplevels_containing_text(text).is_empty()
}

pub(crate) fn toplevel_button(host_text: &str, label_text: &str) -> Option<gtk::Button> {
    let host = toplevels_containing_text(host_text).into_iter().next()?;
    find_button_in(&host, label_text)
}

pub(crate) fn toplevel_shows_title(host_text: &str, title: &str) -> bool {
    toplevels_containing_text(host_text)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::MessageDialog>().ok())
        .any(|dialog| {
            dialog.text().is_some_and(|text| text.as_str() == title)
                && dialog.title().is_some_and(|value| value.as_str() == title)
        })
}

fn widget_contains_text(widget: &gtk::Widget, text: &str) -> bool {
    if let Some(label) = widget.downcast_ref::<gtk::Label>()
        && label.text().contains(text)
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(node) = child {
        if widget_contains_text(&node, text) {
            return true;
        }
        child = node.next_sibling();
    }
    false
}

fn find_button_in(widget: &gtk::Widget, label_text: &str) -> Option<gtk::Button> {
    if let Some(button) = widget.downcast_ref::<gtk::Button>()
        && button
            .child()
            .and_downcast::<gtk::Label>()
            .is_some_and(|label| label.text() == label_text)
    {
        return Some(button.clone());
    }
    let mut child = widget.first_child();
    while let Some(node) = child {
        if let Some(button) = find_button_in(&node, label_text) {
            return Some(button);
        }
        child = node.next_sibling();
    }
    None
}
