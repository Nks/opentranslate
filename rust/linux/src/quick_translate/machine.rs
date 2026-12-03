use opentranslate_core::format_shortcut_for_display;

use crate::copy;

const PLATFORM_LINUX: &str = "linux";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Ignore,
    Disable,
    FirstRegister,
    ReRegister,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DialogKind {
    Unavailable,
    NotApplied,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChordNotice {
    pub(crate) kind: DialogKind,
    pub(crate) title: &'static str,
    pub(crate) message: &'static str,
    pub(crate) detail: String,
}

pub(crate) struct ChordController {
    last_applied: Option<String>,
    last_enabled: bool,
    registrar_built: bool,
    started: bool,
    notified_failure: Option<(String, DialogKind)>,
}

impl ChordController {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            last_applied: None,
            last_enabled: false,
            registrar_built: false,
            started: false,
            notified_failure: None,
        }
    }

    pub(crate) fn decide(&mut self, accelerator: &str, enabled: bool) -> Action {
        if !self.started {
            self.started = true;
            self.last_enabled = enabled;
            if !enabled {
                self.last_applied = Some(accelerator.to_owned());
                return Action::Disable;
            }
            self.registrar_built = true;
            return Action::FirstRegister;
        }
        if self.last_applied.as_deref() == Some(accelerator) && self.last_enabled == enabled {
            return Action::Ignore;
        }
        if !enabled {
            self.last_applied = Some(accelerator.to_owned());
            self.last_enabled = false;
            return Action::Disable;
        }
        self.registrar_built = true;
        if !self.last_enabled {
            return Action::FirstRegister;
        }
        Action::ReRegister
    }

    pub(crate) fn resolve(
        &mut self,
        action: Action,
        accelerator: &str,
        outcome: &Result<(), String>,
    ) -> Option<ChordNotice> {
        match outcome {
            Ok(()) => {
                if matches!(action, Action::FirstRegister | Action::ReRegister) {
                    self.last_applied = Some(accelerator.to_owned());
                    self.last_enabled = true;
                }
                self.notified_failure = None;
                None
            }
            Err(reason) => {
                let kind = match action {
                    Action::FirstRegister => DialogKind::Unavailable,
                    Action::ReRegister => DialogKind::NotApplied,
                    Action::Ignore | Action::Disable => return None,
                };
                if self.notified_failure.as_ref().is_some_and(
                    |(notified_accelerator, notified_kind)| {
                        notified_accelerator == accelerator && *notified_kind == kind
                    },
                ) {
                    return None;
                }
                self.notified_failure = Some((accelerator.to_owned(), kind));
                let (title, message, detail) = match kind {
                    DialogKind::Unavailable => (
                        copy::QT_UNAVAILABLE_TITLE,
                        copy::QT_UNAVAILABLE_MESSAGE,
                        format!("{}\n\nDetails: {reason}", copy::QT_UNAVAILABLE_DETAIL),
                    ),
                    DialogKind::NotApplied => {
                        let previous = self.last_applied.as_deref().map_or_else(
                            || copy::QT_NO_PREVIOUS_SHORTCUT.to_owned(),
                            |applied| format_shortcut_for_display(applied, PLATFORM_LINUX),
                        );
                        (
                            copy::QT_NOT_APPLIED_TITLE,
                            copy::QT_NOT_APPLIED_MESSAGE,
                            copy::qt_not_applied_detail(&previous, reason),
                        )
                    }
                };
                Some(ChordNotice {
                    kind,
                    title,
                    message,
                    detail,
                })
            }
        }
    }
}

#[cfg(test)]
#[path = "machine_notice_tests.rs"]
mod notice_tests;
#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
