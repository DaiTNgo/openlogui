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

pub(crate) use levels::Levels;
pub use log_core::files::names::{file_names, numbered, space_name};

use crate::files::reading::{GoTo, ParsedRow, Stats, clock, clock_ms};
use log_core::filter_index::{ViewIndex, ViewIndexRead};
use log_core::log_format::{FormatChoice, LogFormat};
use log_core::index::view_rows::ViewRows;
use log_core::row_order::{RotationNumbering, RowOrder};
use log_core::space_view::{ParsedFile, build_space_view_listed, build_space_view_with_offsets, space_index};
use log_core::text_metrics::text_cells;
use log_core::view_data::{BoundRows, ViewData};
use log_core::workspace::log_space::LogFile;
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

pub use space::{SpaceFile, Reading, Space};
use space::{CLOCK_TRIES, LINEAGE, STEP_EVERY, Skew, WIDEST_READS, WIDEST_SURE, mark_mismatches, own_time_of};






