//! Highlight — Highlight Rules and Highlight Templates.
//! Belongs here: the Highlight panel, the per-format Templates screen, Template undo; `paint.rs`: the paint types and helpers of a row (R12; the pass that fills them stays in `filter/compute.rs`, one pass for speed).
//! Not here: which rows pass → `filter/`; the pure rule and template types → `log_core::hl_rule`, `log_core::hl_template`; Markers → `marks/`.
//!
mod effective;
pub use effective::SpaceHighlightsExt;
mod undo;
pub use undo::Undo;
pub mod panel;
pub(crate) mod cmds;
pub(crate) mod paint;
pub(crate) mod format_templates;
