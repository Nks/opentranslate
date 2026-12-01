//! Pure quick-translate pieces: the accelerator grammar and its checks, the
//! display format, the registration constraints and the chord detector, ported
//! from `shared/shortcuts/quick-translate.ts`,
//! `electron/services/shortcuts/chord-detector.ts` and the constraint checks of
//! `electron/services/shortcuts/quick-translate-registrar.ts`
//! (`rust/CONTRACT.md` section 7, `rust/research/main-process.md` sections 1, 2, 9).
//! The `Core` orchestration over these lives in `crate::core::quick_translate`.

mod accelerator;
pub(crate) mod chord;
mod display;
pub(crate) mod registrar;

pub use accelerator::{parse_quick_translate_shortcut, validate_quick_translate_shortcut};
pub use chord::KeyEvent;
pub use display::format_shortcut_for_display;

pub(crate) const DEFAULT_QUICK_TRANSLATE_ACCELERATOR: &str = "CommandOrControl+C+C";

pub(crate) const DEFAULT_CHORD_WINDOW_MS: i64 = 500;

pub(crate) const CLIPBOARD_READ_DELAY_MS: u64 = 100;
