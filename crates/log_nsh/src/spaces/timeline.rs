//! A Static Log Space: `log_core::space` reads it; these are the app's paths to it.

pub use log_core::space::{Reading, Space, SpaceFile, file_names, numbered, space_name};
pub(crate) use log_core::space::time_band;
