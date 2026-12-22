//! Filter — Filter, Time Range, Scope (the Focus: which rows pass).
//! Belongs here: the off-thread computation of passing rows, the Scope screen.
//! Not here: painting Highlight Rules → `highlight/` (the paint types and helpers of a row are `highlight/paint.rs`; the one pass that fills them stays in `filter/compute.rs`, R12: it computes both for speed); Search → `search/`. The Filter panel is still drawn in `shell/right_dock.rs` and moves here with ticket 22.
//!
mod undo;
pub use undo::Undo;
pub(crate) mod compute;
pub(crate) mod worked;
pub mod scope;
pub(crate) mod cmds;
