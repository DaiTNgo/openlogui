//! Inspector — the Inspector group of the Bottom View (Inspector, Time band).
//! Belongs here: the Inspector panel for the selected line, the Pretty view of a value, the Time band (Δt between lines).
//! Not here: the Bottom View's layout and drag → `bottom/`; the status bar Δt (`view/delta.rs`); the length of time `Span` → `log_core::duration_fmt` (R12 split of `time_delta.rs`: done).
//!
//! The Inspector: the current line exactly as stored, in full, with its
//! block (its Parent Line and every Continuation Line of it; the current
//! line's row tinted when there are two or more). It sits where `panels`
//! puts it (a tab of the Bottom View by default); its tab says the file, the
//! line and the file's whole path, then the Pretty switch. Above the text,
//! the Time band says how long since the lines it is measured from
//! (`time_delta`); it is not part of the text, so selecting all and copying
//! copies the lines only. Pretty (`pretty`) lays out the JSON of a line one
//! key a row; it only shows it so: a copy, a Marker and a Match still count
//! in bytes of the stored lines. Under a Record Row's text come the resource
//! and scope its line says for all its records (`around`, ADR-0055).


mod around;
mod band;
pub(crate) mod cmds;
mod panel;
pub(crate) use log_core::pretty_json as pretty;
pub(crate) use crate::spaces::timeline::time_band;
pub(crate) use around::record_said;

pub use panel::{body, pretty_on, pretty_switch, toggle_pretty};
