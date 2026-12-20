//! Filter — Filter, Time Range, Scope (the Focus: which rows pass).
//! Belongs here: the off-thread computation of passing rows, the Scope screen.
//! Not here: painting Highlight Rules (the paints part of `filter_hl.rs`, R12 split pending) → `highlight/`; the Filter panel (still in `shell/right_dock.rs`) → here later; Search → `search/`.
//!
mod undo;
pub use undo::Undo;
pub(crate) mod compute;
pub mod scope;
pub(crate) mod cmds;
