use super::DEFAULT_CHORD_WINDOW_MS;
use crate::types::quick_translate::ParsedShortcut;

/// A normalized keydown forwarded by the UI (CONTRACT section 7).
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct KeyEvent {
    pub(crate) key: String,
    pub(crate) meta: bool,
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

/// Port of `chord-detector.ts` plus the `key-observer.ts` keydown filter: it
/// consumes `(key event, now_ms)` stamps the injected `Clock` provides and
/// answers whether the chord fired. A single chord fires on every matching
/// press; a double chord needs a second matching press inside the window, at
/// most `window_ms` and strictly more than zero milliseconds after the first.
/// There is no keyup handling, so releasing the modifier never resets the
/// window (`main-process.md` trap 7).
pub(crate) struct ChordDetector {
    key: String,
    primary_modifier: String,
    double_chord: bool,
    window_ms: i64,
    last_tap_ms: i64,
}

impl ChordDetector {
    pub(crate) fn new(shortcut: &ParsedShortcut) -> Self {
        Self::with_window_ms(shortcut, DEFAULT_CHORD_WINDOW_MS)
    }

    pub(crate) fn with_window_ms(shortcut: &ParsedShortcut, window_ms: i64) -> Self {
        Self {
            key: shortcut.key.clone(),
            primary_modifier: shortcut.modifier.clone(),
            double_chord: shortcut.chord == "double",
            window_ms,
            last_tap_ms: 0,
        }
    }

    #[must_use]
    pub(crate) fn on_key_down(&mut self, event: &KeyEvent, now_ms: i64) -> bool {
        if event.key != self.key {
            return false;
        }
        if !self.primary_modifier_held(event) {
            return false;
        }
        self.tap(now_ms)
    }

    #[must_use]
    fn tap(&mut self, now_ms: i64) -> bool {
        if !self.double_chord {
            return true;
        }
        let elapsed = now_ms - self.last_tap_ms;
        if elapsed > 0 && elapsed <= self.window_ms {
            self.last_tap_ms = 0;
            return true;
        }
        self.last_tap_ms = now_ms;
        false
    }

    pub(crate) fn reset(&mut self) {
        self.last_tap_ms = 0;
    }

    fn primary_modifier_held(&self, event: &KeyEvent) -> bool {
        if self.primary_modifier == "meta" {
            event.meta
        } else {
            event.ctrl
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChordDetector, KeyEvent};
    use crate::types::quick_translate::ParsedShortcut;

    fn shortcut(modifier: &str, key: &str, chord: &str) -> ParsedShortcut {
        ParsedShortcut {
            modifier: modifier.to_owned(),
            modifiers: vec![modifier.to_owned()],
            key: key.to_owned(),
            chord: chord.to_owned(),
        }
    }

    fn press(key: &str, meta: bool, ctrl: bool) -> KeyEvent {
        KeyEvent {
            key: key.to_owned(),
            meta,
            ctrl,
            alt: false,
            shift: false,
        }
    }

    fn ctrl_chord(window_ms: i64) -> ChordDetector {
        ChordDetector::with_window_ms(&shortcut("ctrl", "C", "double"), window_ms)
    }

    fn ctrl_tap() -> KeyEvent {
        press("C", false, true)
    }

    #[test]
    fn fires_callback_on_double_tap_within_window() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(detector.on_key_down(&ctrl_tap(), 1200));
    }

    #[test]
    fn does_not_fire_on_single_tap() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&ctrl_tap(), 1600));
    }

    #[test]
    fn does_not_fire_when_second_tap_is_outside_window() {
        let mut detector = ctrl_chord(300);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&ctrl_tap(), 1400));
    }

    #[test]
    fn reset_clears_the_pending_state() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        detector.reset();
        assert!(!detector.on_key_down(&ctrl_tap(), 1100));
    }

    #[test]
    fn fires_again_after_a_successful_chord_and_new_sequence() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(detector.on_key_down(&ctrl_tap(), 1100));
        assert!(!detector.on_key_down(&ctrl_tap(), 1700));
        assert!(detector.on_key_down(&ctrl_tap(), 1800));
    }

    #[test]
    fn window_is_inclusive_at_the_upper_bound() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(detector.on_key_down(&ctrl_tap(), 1500));
    }

    #[test]
    fn one_millisecond_beyond_the_window_starts_a_new_sequence() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&ctrl_tap(), 1501));
        assert!(detector.on_key_down(&ctrl_tap(), 1900));
    }

    #[test]
    fn a_same_millisecond_second_press_is_treated_as_a_first_tap() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(detector.on_key_down(&ctrl_tap(), 1100));
    }

    #[test]
    fn a_different_key_between_presses_neither_fires_nor_resets() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&press("X", false, true), 1100));
        assert!(detector.on_key_down(&ctrl_tap(), 1300));
    }

    #[test]
    fn a_press_without_the_modifier_neither_fires_nor_resets() {
        let mut detector = ctrl_chord(500);
        assert!(!detector.on_key_down(&ctrl_tap(), 1000));
        assert!(!detector.on_key_down(&press("C", false, false), 1100));
        assert!(detector.on_key_down(&ctrl_tap(), 1200));
    }

    #[test]
    fn meta_primary_checks_the_meta_flag_only() {
        let mut detector = ChordDetector::with_window_ms(&shortcut("meta", "C", "double"), 500);
        assert!(!detector.on_key_down(&press("C", false, true), 1000));
        assert!(!detector.on_key_down(&press("C", true, false), 1010));
        assert!(detector.on_key_down(&press("C", true, false), 1200));
    }

    #[test]
    fn single_chord_fires_on_every_matching_press() {
        let mut detector = ChordDetector::new(&shortcut("ctrl", "T", "single"));
        assert!(detector.on_key_down(&press("T", false, true), 1000));
        assert!(detector.on_key_down(&press("T", false, true), 6000));
        assert!(!detector.on_key_down(&press("X", false, true), 6100));
        assert!(!detector.on_key_down(&press("T", false, false), 6200));
    }
}
