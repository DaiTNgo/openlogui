//! What a Live Log Space holds: for each file followed on a Device, its
//! lines as they arrive from its source (log_core's `RemoteFileSource` or
//! `RemoteCommandSource`, or a test's fake), its Breaks, and where it stands
//! (Paused, cleared, reading older lines, reconnecting). The lines of a
//! Remote File or a Remote Command are kept on disk in its Remote Cache, the
//! others in memory, and read through a Line Index, so new lines are only
//! added: the Log Space built from them takes the new rows at its end. It also
//! keeps the order the lines came in, which Row Order Received shows. No nsh
//! in here.

use log_core::device::Follow;
use crate::spaces::timeline::{Space, SpaceFile};
use log_core::index::{BytesSource, ChainSource, DiskSource, HandleBudget};
use log_core::remote::cache::{Checkpoint, RemoteCache};
use log_core::index::file::{Extended, IndexedFile};
use log_core::index::indexing::IndexOptions;
use log_core::index::source::ByteSource as Bytes;
use log_core::index::view_rows::{ViewRows, pack};
use log_core::live::source::EarlierFile;
use log_core::live::{BreakKind, SourceCommand, SourceEvent, SourceHandle, SourceStatus};
use log_core::row_order::RowOrder;
use log_core::scope::{LineKeeper, ScopeTest, SourceKind};
use log_core::space_view::ParsedFile;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod limits;
mod text;
mod file;
mod space;
#[cfg(test)]
mod tests;

pub use limits::{BROWSER_KEY, LOGCAT_KEY, TERMINAL_KEY, key_of_path, now, grouped, Limits, Top, Lost, backoff};
#[allow(unused_imports)]
use text::{Text, Change, refs, lens_of};
pub use file::{LiveFile, BrowserLink, ClearedText};
#[allow(unused_imports)]
use file::{joined, NEXT_UID, OUTSIDE, ANY_OUTSIDE, publish_outside, is_outside, whole_runs, Note, memchr_nl};
pub use space::{LiveSpace, CLOCK_OFFSET_MAX_MS, CLOCK_OFFSET_STEP_MS, Prepared, Plan, LINES_PER_PUMP};
#[allow(unused_imports)]
use space::{arrival_rows};
