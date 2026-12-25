//! The Log Format library: the built-in formats, and the user's (new ones, and
//! built-ins they edited) kept in `log_formats.json` under the config folder
//! (`log_format`'s `LogFormatStore`). A file uses the first format whose glob
//! matches its name (`log_format::resolve`), and is indexed with it: lines it
//! does not match are read by Auto-detect.
//!
//! Belongs here: the built-in formats, the library and per-file choices on
//! disk, which format a file reads with, reading it with that format.
//! Not here: the Log Format Template language and matching → `log_format`;
//! Reader Plugins → `plugin`; the editor, its Undo and the pages → the UI
//! crate.

mod built_ins;
mod resolve;
mod store;

pub use built_ins::{BUILT_IN, OTLP_FORMAT_ID, RAW_FORMAT_ID, built_in, globs_of, is_built_in, is_listed};
pub use resolve::{fields_of, format_for, mismatches, options_of, other_format_reads, parsed_along, parsed_along_with_progress, parsed_under_scope};
#[cfg(test)]
pub use resolve::parsed_as;
pub use store::{choices_path, choose_for, chosen_for, library, save, store_path};
use store::file_choices;
#[cfg(test)]
use store::merge;
