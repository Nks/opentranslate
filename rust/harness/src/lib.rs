//! The Rust side of the contract replay for the storage channels
//! (`rust/CONTRACT.md` section 9): reads JSON request lines, drives
//! `opentranslate_core::core::Core`, and writes the response and effect lines
//! the Node oracle writes for the same input.

mod channels;
mod dumps;
mod effects;
mod lines;
mod seams;
mod seed;
mod session;

pub use session::Session;
