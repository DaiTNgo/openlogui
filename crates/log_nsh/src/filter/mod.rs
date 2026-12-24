//! Filter — Filter, Time Range, Scope (the Focus: which rows pass).
//! Belongs here: the off-thread computation of passing rows, the Scope screen, the Filter panel (`panel.rs`), the cards of the columns and the value list of one, which the Scope panel draws too (`columns.rs`, `values.rs`).
//! Not here: painting Highlight Rules → `highlight/` (the paint types and helpers of a row are `highlight/paint.rs`; the one pass that fills them stays in `filter/compute.rs`, R12: it computes both for speed); Search → `search/`. `shell/right_dock.rs` keeps the dock and calls the Filter panel.
//!
mod undo;
pub use undo::Undo;
mod state;
mod summary;
pub use state::Filter;
pub(crate) mod compute;
pub(crate) mod worked;
pub(crate) mod grow;
pub(crate) mod columns;
pub(crate) mod panel;
pub(crate) mod values;
