//! Where each row of a merged space in Row Order Time sorts: what a batch
//! with lines older than the last row is placed by (`append.rs`).
//!
//! The merge takes the files' next lines, the earliest first, so a file's
//! lines keep their order even when one is earlier than the line above it.
//! That is the same as sorting by (the greatest time of the file's lines so
//! far, file, line): the row's peak. The peaks never go down from one row to
//! the next, so the place of a new line is found by halves.

use crate::chunked::Chunked;
use crate::index::meta::{LineMeta, NO_TIME};
use super::space::Space;

/// The peak of a line with no time: after every timed line.
pub(super) const UNTIMED: i64 = i64::MAX;

/// Empty unless the space is a Live one, merged from several files in Row
/// Order Time.
/// Shared in chunks with the builds it was appended to.
#[derive(Clone, Default)]
pub(super) struct Peaks {
    /// The peak of each row (µs, Clock Offset added).
    pub(super) rows: Chunked<i64>,
    /// The peak of each file's last row (`i64::MIN`: none).
    pub(super) files: Vec<i64>,
}

impl Space {
    /// Lines held in memory only (a Live Log Space): a Static one never takes more.
    pub(super) fn peaked(&self) -> bool {
        self.files.len() > 1 && self.order.is_time() && self.files.iter().all(|f| f.held)
    }

    /// The time a line that is no Continuation Line sorts by in the merge.
    pub(super) fn merge_time(&self, file: usize, m: &LineMeta) -> i64 {
        if m.ts_us == NO_TIME { UNTIMED } else { m.ts_us.saturating_add(self.offset_of(file)) }
    }

    /// Takes the rows after those `peaks` has.
    pub(super) fn track_peaks(&self, peaks: &mut Peaks) {
        if !self.peaked() {
            return;
        }
        peaks.files.resize(self.files.len(), i64::MIN);
        // Each file's index is locked once, not once a row.
        let data: Vec<_> = self.files.iter().map(|f| f.parsed.indexed.as_ref().map(|ix| ix.indexed.data.read())).collect();
        let mut top = peaks.rows.len().checked_sub(1).and_then(|r| peaks.rows.get(r).copied()).unwrap_or(i64::MIN);
        for row in peaks.rows.len()..self.len() {
            let Some((f, line)) = self.at(row) else {
                peaks.rows.push(top);
                continue;
            };
            if let Some(m) = data.get(f).and_then(|d| d.as_ref()).and_then(|d| d.file.meta.get(line)) {
                if m.parent_dist == 0 {
                    top = top.max(self.merge_time(f, m));
                }
            }
            peaks.rows.push(top);
            if let Some(peak) = peaks.files.get_mut(f) {
                *peak = top;
            }
        }
    }
}
