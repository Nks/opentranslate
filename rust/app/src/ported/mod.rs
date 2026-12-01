//! Unit ports folded into the core (ADR-015): the gated rust-anything ports of
//! `shared/errors/`, `shared/shortcuts/` and `shared/documents/`, plus the `js` and `utf16`
//! helpers they share.

pub mod docformats;
pub mod errors;
pub mod js;
pub mod js_wire;
pub mod shortcuts;
pub mod utf16;
