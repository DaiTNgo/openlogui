//! Formats — Log Formats and Reader Plugins.
//! Belongs here: the Log Format library and detection, the Log Format editor page (not applying a format to a Log Space: `live/format_apply.rs`), Reader Plugins and their page.
//! Not here: applying a format's columns to rows → `view/`; format Highlight Templates → `highlight/`; OTel → `otel/`.
//!
//! The Log Format library of the app: the built-in formats, and the user's
//! (new ones, and built-ins they edited) kept in `log_formats.json` under the
//! config folder (`log_core`'s `LogFormatStore`). A file uses the first
//! format whose glob matches its name (`log_core::log_format::resolve`), and
//! is indexed with it: lines it does not match are read by Auto-detect. No
//! nsh in here.

mod undo;
pub use undo::Undo;
pub(crate) mod editor;
mod built_ins;
mod store;
pub(crate) mod plugins;
pub(crate) mod plugins_page;

mod resolve;

pub(crate) use built_ins::{OTLP_FORMAT_ID, globs_of, is_built_in};
#[cfg(test)]
pub(crate) use built_ins::{BUILT_IN, built_in};
pub use resolve::fields_of;
pub(crate) use resolve::{format_for, mismatches, options_of, parsed_along, parsed_under_scope};
pub(crate) use store::{choose_for, chosen_for, library, save};
use store::file_choices;
#[cfg(test)]
use store::merge;
#[cfg(test)]
pub(crate) use resolve::parsed_as;
