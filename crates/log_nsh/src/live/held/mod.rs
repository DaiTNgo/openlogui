//! What a Live Log Space holds: for each file followed on a Device, its
//! lines as they arrive from its source (log_core's `RemoteFileSource` or
//! `RemoteCommandSource`, or a test's fake), its Breaks, and where it stands
//! (Paused, cleared, reading older lines, reconnecting). The lines of a
//! Remote File or a Remote Command are kept on disk in its Remote Cache, the
//! others in memory, and read through a Line Index, so new lines are only
//! added: the Log Space built from them takes the new rows at its end. It also
//! keeps the order the lines came in, which Row Order Received shows. No nsh
//! in here.


mod limits;
mod text;
mod file;
mod space;
#[cfg(test)]
mod tests;

pub use limits::{BROWSER_KEY, LOGCAT_KEY, TERMINAL_KEY, key_of_path, grouped, Limits, Top};
#[cfg(test)]
use text::{refs, lens_of};
pub use file::{LiveFile, ClearedText, OutsideScope};
#[cfg(test)]
use file::whole_runs;
pub use space::{LiveSpace, Prepared};
#[cfg(test)]
use space::arrival_rows;
