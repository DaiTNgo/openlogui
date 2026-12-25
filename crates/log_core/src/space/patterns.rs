//! What mining the Line Patterns of a Log Space needs of it, for both servers: the
//! Scan's sources, the time of a row, and what a typed "new since" time reads as.

use super::Space;
use crate::index::file::IndexedFile;
use crate::pattern::scan::{LineSource, PatternLine};
use smol_str::SmolStr;
use std::ops::Range;
use std::sync::Arc;

/// A file's lines, parsed again with no Row Cache.
impl LineSource for IndexedFile {
    fn lines(&self) -> usize {
        self.len()
    }

    fn read(&self, block: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
        let entries = self.parse_uncached(block.clone());
        if entries.len() < block.len() {
            return Err("the file no longer has these lines".into());
        }
        Ok(entries
            .into_iter()
            .map(|e| {
                if e.is_continuation() {
                    return None;
                }
                let tag = e.tag();
                Some(PatternLine {
                    message: e.payload().to_string(),
                    level: e.level,
                    module: (!tag.is_empty()).then(|| SmolStr::new(tag)),
                    timed: e.has_time,
                })
            })
            .collect())
    }
}

/// A file with no lines read (not found, or not read yet).
struct NoLines;

impl LineSource for NoLines {
    fn lines(&self) -> usize {
        0
    }

    fn read(&self, _: Range<usize>) -> Result<Vec<Option<PatternLine>>, String> {
        Ok(Vec::new())
    }
}

/// The files of a Log Space, as the Scan reads them: in the Log Space's file order.
pub fn sources_of(space: &Space) -> Vec<Arc<dyn LineSource>> {
    (0..space.files.len())
        .map(|i| match space.file_parsed(i).and_then(|p| p.indexed.clone()) {
            Some(f) => f as Arc<dyn LineSource>,
            None => Arc::new(NoLines) as Arc<dyn LineSource>,
        })
        .collect()
}

/// The time (seconds) of the nearest row with a time of its own at or before
/// (`back`) or after `row`: a Continuation Line has none.
pub fn own_time(space: &Space, mut row: usize, back: bool) -> Option<f64> {
    for _ in 0..2000 {
        match space.row_time(row)? {
            (Some(us), _) => return Some(us as f64 / 1e6),
            (None, _) => {}
        }
        row = if back { row.checked_sub(1)? } else { row + 1 };
    }
    None
}

/// What the New since field reads as: a time in any form the Filter's Time
/// fields read (`10:05`, `-15m` back from the newest line, a date), on the
/// log's own clock. `None` when it cannot be read.
pub fn read_since(typed: &str, space: &Space) -> Option<f64> {
    let n = space.len();
    if n == 0 {
        return None;
    }
    let newest = own_time(space, n - 1, true);
    let anchor = own_time(space, 0, false).map_or(0.0, |t| (t / 86400.0).floor() * 86400.0);
    let resolved = crate::filter::resolve_relative(typed, newest);
    crate::filter::parse_time_bound(&resolved, anchor).ok().flatten()
}
