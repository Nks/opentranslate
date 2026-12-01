use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use opentranslate_core::history::iso_utc;
use opentranslate_core::{Clock, IdSource};

use crate::lines::{NO_PINNED_CLOCK_MESSAGE, NO_PINNED_UUID_MESSAGE};

#[derive(Default)]
pub(crate) struct Violations {
    first: Mutex<Option<&'static str>>,
}

impl Violations {
    fn lock(&self) -> MutexGuard<'_, Option<&'static str>> {
        self.first.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn note(&self, message: &'static str) {
        let mut guard = self.lock();
        if guard.is_none() {
            *guard = Some(message);
        }
    }

    pub(crate) fn take(&self) -> Option<&'static str> {
        (*self.lock()).take()
    }

    pub(crate) fn clear(&self) {
        *self.lock() = None;
    }
}

pub(crate) struct PinnedClock {
    pinned_ms: Mutex<Option<i64>>,
    violations: Arc<Violations>,
}

impl PinnedClock {
    pub(crate) fn new(violations: Arc<Violations>) -> Self {
        Self {
            pinned_ms: Mutex::new(None),
            violations,
        }
    }

    pub(crate) fn pin(&self, ms: f64) {
        *self
            .pinned_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(truncate_to_ms(ms));
    }

    pub(crate) fn is_pinned(&self) -> bool {
        self.pinned_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    fn pinned_or_note(&self) -> Option<i64> {
        let guard = self
            .pinned_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(ms) = *guard {
            return Some(ms);
        }
        self.violations.note(NO_PINNED_CLOCK_MESSAGE);
        None
    }
}

impl Clock for PinnedClock {
    fn now_ms(&self) -> i64 {
        self.pinned_or_note().unwrap_or(0)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.pinned_or_note().unwrap_or(0))
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn truncate_to_ms(ms: f64) -> i64 {
    ms.trunc() as i64
}

pub(crate) struct PinnedIds {
    queue: Mutex<VecDeque<String>>,
    violations: Arc<Violations>,
}

impl PinnedIds {
    pub(crate) fn new(violations: Arc<Violations>) -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            violations,
        }
    }

    pub(crate) fn queue_id(&self, value: &str) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(value.to_owned());
    }

    pub(crate) fn has_queued(&self) -> bool {
        !self
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    pub(crate) fn take_queued(&self) -> Option<String> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
    }
}

impl IdSource for PinnedIds {
    fn uuid_v4(&self) -> String {
        let next = self
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front();
        if let Some(id) = next {
            return id;
        }
        self.violations.note(NO_PINNED_UUID_MESSAGE);
        String::new()
    }
}
