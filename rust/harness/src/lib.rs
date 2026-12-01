//! The Rust side of the contract replay (CONTRACT section 9): reads JSON
//! request lines, drives `opentranslate_core::core::Core`, and writes the
//! response and effect lines the Node oracle writes for the same input —
//! storage channels plus the provider, language, translation and document
//! channels, against the shared fake provider.

//! Rust side of the contract replay (CONTRACT section 9): request lines in,
//! response and effect lines out, driving `opentranslate_core`. The fake
//! provider runs under the node runtime named by the `ORACLE_NODE`
//! environment variable (default `node`), so the runner can pin the exact
//! binary it uses for the oracle.

mod attribution;
mod call_context;
mod calls;
mod channels;
mod child;
mod document_files;
mod document_requests;
mod documents_tree;
mod dumps;
mod effects;
mod fake;
mod lines;
mod quick_translate;
mod seams;
mod seed;
mod service_account;
mod session;

pub use session::Session;
