//! Lines out of the bytes of a file that is still being written, for the live
//! sources and for the reads over SSH: cut as the bytes come (`splitter`), or
//! from the end of the file back to a Starting Time (`backward`), by the time
//! a line says (`line_time`).

pub mod backward;
pub mod line_time;
pub mod splitter;
