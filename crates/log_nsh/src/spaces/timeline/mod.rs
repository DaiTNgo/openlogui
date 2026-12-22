//! A Static Log Space: files opened together, read as one timeline merged by
//! timestamp (`log_core`'s `build_space_view`). Every file is read through its
//! Line Index, so no row text is kept: the rows on screen are read again. No
//! nsh in here.

mod levels;
mod scan;
mod space;
mod open;
mod append;
mod alone;
mod rows;
mod time;
pub(crate) mod time_band;
mod stats;
#[cfg(test)] mod tests;

pub use log_core::files::names::{file_names, numbered, space_name};


pub use space::{SpaceFile, Reading, Space};
use space::{CLOCK_TRIES, LINEAGE, STEP_EVERY, Skew, mark_mismatches, own_time_of};






