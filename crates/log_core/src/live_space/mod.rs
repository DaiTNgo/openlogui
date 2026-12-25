//! What a Live Log Space holds: for each file followed on a Device, its
//! lines as they arrive from its source (`RemoteFileSource` or
//! `RemoteCommandSource`, or a test's fake), its Breaks, and where it stands
//! (Paused, cleared, reading older lines, reconnecting). The lines of a
//! Remote File or a Remote Command are kept on disk in its Remote Cache, the
//! others in memory, and read through a Line Index, so new lines are only
//! added: the Log Space built from them takes the new rows at its end. It also
//! keeps the order the lines came in, which Row Order Received shows.
//!
//! Belongs here: the held lines of a Live Log Space, its Live Window, the
//! build of its rows, the Device key of this computer and how a Device is
//! named in what the lines say.
//! Not here: the sources → `live`, `device`; the Static Log Space → `space`;
//! the tick that pumps a Live Log Space, its Terminal and its screens → the
//! UI crate.

mod device_words;
mod limits;
mod probe;
mod text;
mod file;
mod found_rows;
mod pending;
mod reread;
mod space;
#[cfg(test)]
mod tests;

pub use device_words::{LOCAL_DEVICE, shown_device, shown_device_here, shown_source, shown_source_here, this_computer};
pub use limits::{BROWSER_KEY, LOGCAT_KEY, TERMINAL_KEY, key_of_path, backoff, Limits, Lost, Top};
#[cfg(any(test, feature = "testing"))]
pub use probe::{Builds, take_builds};
pub use file::{BrowserLink, LiveFile, ClearedText, OutsideScope, own_format};
pub use reread::{Reread, RereadDone, reread};
#[cfg(test)]
use file::whole_runs;
pub use space::{LiveSpace, SpaceFlags, Plan, Prepared, CLOCK_OFFSET_MAX_MS, CLOCK_OFFSET_STEP_MS, LINES_PER_PUMP};
