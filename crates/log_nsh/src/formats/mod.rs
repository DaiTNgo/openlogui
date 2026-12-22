//! Formats — Log Formats and Reader Plugins.
//! Belongs here: the Log Format editor page (not applying a format to a Log Space: `live/format_apply.rs`), Reader Plugins and their page, and the app's paths to the Log Format library (the library and detection themselves: `log_core::formats`).
//! Not here: applying a format's columns to rows → `view/`; format Highlight Templates → `highlight/`; OTel → `otel/`.
mod undo;
pub use undo::Undo;
pub(crate) mod editor;
pub(crate) mod plugins;
pub(crate) mod plugins_page;

// The library itself is `log_core::formats`; these are the app's paths to it.
pub use log_core::formats::fields_of;
pub(crate) use log_core::formats::{OTLP_FORMAT_ID, choose_for, chosen_for, format_for, globs_of, is_built_in, library, options_of, save, mismatches, parsed_along, parsed_under_scope};
#[cfg(test)]
pub(crate) use log_core::formats::built_in;
