//! Highlight — Highlight Rules and Highlight Templates.
//! Belongs here: the Highlight state of a View (`of_view.rs`: the user's is its Log Space's, an agent's tab keeps its own), the Highlight panel, the per-format Templates screen, Template undo; `paint.rs`: the paint types and helpers of a row (R12; the pass that fills them stays in `filter/compute.rs`, one pass for speed).
//! Not here: which rows pass → `filter/`; the pure rule and template types → `log_core::hl_rule`, `log_core::hl_template`; Markers → `marks/`.
//!
mod effective;
pub use effective::SpaceHighlightsExt;
mod undo;
pub(crate) mod reorder;
pub use undo::Undo;
mod state;
mod rules;
pub use state::Highlights;
pub(crate) mod panel;
pub(crate) mod paint;
pub(crate) mod grow;
pub(crate) mod of_view;
pub(crate) mod format_templates;
