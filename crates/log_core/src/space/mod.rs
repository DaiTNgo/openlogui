//! A Static Log Space: files opened together, read as one timeline merged by
//! timestamp (`build_space_view`). Every file is read through its Line Index,
//! so no row text is kept: the rows on screen are read again.
//!
//! Belongs here: reading the files of a Log Space, its rows and their cells
//! (`reading`, `out`), what is counted over them (`count`), the Time band.
//! Not here: the Row Order itself → `row_order`; the merged view and its
//! Filter index → `space_view`, `filter_index`; the Telemetry Model's
//! timeline → `timeline`; Log Formats → `formats`; colors and painting → the
//! UI crate.

mod levels;
mod scan;
mod space;
mod open;
mod peaks;
mod append;
mod alone;
mod relabel;
mod rows;
mod time;
mod out;
mod count;
pub mod patterns;
pub mod reading;
pub mod time_band;
mod stats;
#[cfg(any(test, feature = "testing"))]
pub mod probe;
#[cfg(test)]
mod tests;

pub use crate::files::names::{file_names, numbered, space_name};


pub use rows::Trimmed;
pub use space::{SpaceFile, Reading, Space};
use space::{CLOCK_TRIES, LINEAGE, STEP_EVERY, Skew, mark_mismatches, own_time_of};
