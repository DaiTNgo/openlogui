//! Highlight — Highlight Rules and Highlight Templates.
//! Belongs here: the Highlight panel, the per-format Templates screen, Template undo; the paints part of `filter_hl.rs` once split (R12, pending).
//! Not here: which rows pass → `filter/`; the pure rule and template types → `log_core::hl_rule`, `log_core::hl_template`; Markers → `marks/`.
//!
pub mod panel;
pub(crate) mod format_templates;
