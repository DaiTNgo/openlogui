//! Held: the rows of many lines at once, and of the Breaks.
//!
//! A build that only added lines keeps the rows there were (the same
//! `Space::lineage`), so what was found holds. When rows moved, every line
//! asked for is found in one pass over the rows, not one pass each.

use super::space::{LiveSpace, Prepared};
use crate::space::Space;
use std::collections::{BTreeMap, HashMap};

/// The rows found for the Breaks of one build and those added to it.
#[derive(Debug, Default)]
pub(super) struct BreakRows {
    lineage: Option<u64>,
    /// The rows looked through, and each file's lines among them.
    rows: usize,
    lines: Vec<usize>,
    /// (file, line) of a Break to its row.
    found: HashMap<(usize, usize), usize>,
}

impl BreakRows {
    /// Find the Breaks of `live` not placed yet: one added at a line that
    /// came since the last call is looked for only in the rows that came.
    fn place(&mut self, live: &LiveSpace, space: &Space) {
        if self.lineage != Some(space.lineage()) || self.rows > space.len() {
            *self = Self { lineage: Some(space.lineage()), ..Self::default() };
        }
        let (mut above, mut after) = (Vec::new(), Vec::new());
        for (i, f) in live.files.iter().enumerate() {
            // A Break after the last line of the build waits for the next line.
            let had = live.had.get(i).copied().unwrap_or(0);
            for &pos in f.breaks.range(..had).map(|(pos, _)| pos) {
                if self.found.contains_key(&(i, pos)) {
                    continue;
                }
                if self.lines.get(i).is_some_and(|&n| pos >= n) { after.push((i, pos)) } else { above.push((i, pos)) }
            }
        }
        for (wanted, from) in [(above, 0), (after, self.rows)] {
            if !wanted.is_empty() {
                let rows = space.rows_of(&wanted, from);
                self.found.extend(wanted.into_iter().zip(rows).filter_map(|(k, r)| Some((k, r?))));
            }
        }
        self.rows = space.len();
        self.lines.clone_from(&live.had);
    }
}

impl LiveSpace {
    /// Whether taking in `p` may move rows of the last build. When not, a
    /// row held before (a Bookmark's) is still the row of the same line.
    pub fn rows_move(&self, p: &Prepared) -> bool {
        self.built.as_ref().is_none_or(|b| b.lineage() != p.space.lineage())
    }

    /// The rows of the last build (or of file `part` alone) of those of
    /// `lines` (as [`Self::row_held`] takes them) still held, found in one
    /// pass over the rows.
    pub fn rows_held_of(&self, lines: &[(usize, i64)], part: Option<usize>) -> HashMap<(usize, i64), usize> {
        let Some(space) = self.built.as_ref() else { return HashMap::new() };
        let held: Vec<((usize, i64), (usize, usize))> = lines.iter().filter_map(|&(i, seq)| Some(((i, seq), (i, self.line_held(i, seq)?)))).collect();
        if part.is_some() {
            return held.into_iter().map(|(key, (_, line))| (key, line)).collect();
        }
        let wanted: Vec<(usize, usize)> = held.iter().map(|h| h.1).collect();
        let rows = space.rows_of(&wanted, 0);
        held.into_iter().zip(rows).filter_map(|((key, _), row)| Some((key, row?))).collect()
    }

    /// The Breaks drawn above rows of `space` (built from this space), by row.
    pub fn break_rows(&self, space: &Space) -> BTreeMap<usize, String> {
        let breaks = self.files.iter().enumerate().flat_map(|(i, f)| f.breaks.iter().map(move |(&pos, text)| ((i, pos), text)));
        // What is found is kept only for the last build as it was taken in:
        // another space, or a change waiting for a build, is looked up anew.
        let last = !self.rebuild && self.built.as_ref().is_some_and(|b| b.lineage() == space.lineage() && b.len() == space.len());
        if last {
            let mut cache = self.break_cache.lock().unwrap();
            cache.place(self, space);
            return breaks.filter_map(|(key, text)| Some((*cache.found.get(&key)?, text.clone()))).collect();
        }
        let (wanted, texts): (Vec<(usize, usize)>, Vec<&String>) = breaks.unzip();
        if wanted.is_empty() {
            return BTreeMap::new();
        }
        space.rows_of(&wanted, 0).into_iter().zip(texts).filter_map(|(row, text)| Some((row?, text.clone()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Follow;
    use crate::index::indexing::IndexOptions;
    use crate::index::view_rows::looked;
    use crate::live::{SourceEvent, SourceHandle};
    use crate::row_order::RowOrder;
    use super::super::file::LiveFile;
    use super::super::limits::Limits;

    type Tx = async_channel::Sender<SourceEvent>;

    fn space(order: RowOrder, files: usize, window: usize) -> (LiveSpace, Vec<Tx>) {
        let mut s = LiveSpace::new("api".into(), Limits { window, step: 10, full: 1000 }).with_order(order);
        let senders = (0..files)
            .map(|i| {
                let (tx, events) = async_channel::unbounded();
                let (commands, _rx) = async_channel::unbounded();
                let path = format!("/var/log/{i}.log");
                s.add(LiveFile::new(format!("{i}.log"), "prod-2".into(), Follow::File(path), SourceHandle { events, commands }, IndexOptions::default(), window));
                tx
            })
            .collect();
        (s, senders)
    }

    fn feed(tx: &Tx, from: usize, to: usize) {
        let lines = (from..to).map(|n| format!("2026-12-08 10:00:{:02}.{:03} INFO line {n}", n / 7 % 60, n % 1000)).collect();
        tx.try_send(SourceEvent::Append { lines, bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    }

    /// The Breaks by a scan for each.
    fn scanned(s: &LiveSpace, sp: &Space) -> BTreeMap<usize, String> {
        s.files.iter().enumerate().flat_map(|(i, f)| f.breaks.iter().filter_map(move |(&pos, t)| Some((sp.row_of(i, pos)?, t.clone())))).collect()
    }

    /// A Break at the end of each file, and one in the middle.
    fn mark(s: &mut LiveSpace, text: &str) {
        for f in &mut s.files {
            let held = f.held();
            f.breaks.insert(held, format!("{text} at the end"));
            f.breaks.insert(held / 2, format!("{text} in the middle"));
        }
    }

    #[test]
    fn breaks_and_held_lines_have_the_rows_a_scan_gives_in_each_order() {
        for (order, files) in [(RowOrder::Received, 1), (RowOrder::Received, 3), (RowOrder::Time, 1), (RowOrder::Time, 3), (RowOrder::File, 3)] {
            // A window the lines outgrow, so rows move and lines leave.
            let (mut s, tx) = space(order, files, 60);
            let mut lines = Vec::new();
            for tick in 0..12 {
                for (i, tx) in tx.iter().enumerate() {
                    feed(tx, tick * 10 + i, tick * 10 + i + 9);
                }
                s.pump();
                let sp = s.build(8, 2).unwrap();
                assert_eq!(s.break_rows(&sp), scanned(&s, &sp), "{order:?} {files} tick {tick}");
                // Asked again, from what was kept.
                assert_eq!(s.break_rows(&sp), scanned(&s, &sp), "{order:?} {files} tick {tick}");
                lines.extend(s.lines_since(&[], None).into_iter().step_by(11));
                for part in [None, Some(0)] {
                    let of: Vec<(usize, i64)> = lines.iter().copied().filter(|l| part.is_none_or(|p| l.0 == p)).collect();
                    let found = s.rows_held_of(&of, part);
                    for &(i, seq) in &of {
                        assert_eq!(found.get(&(i, seq)).copied(), s.row_held(i, seq, part), "{order:?} {files} tick {tick} line {seq} of {i}");
                    }
                }
                if tick % 3 == 0 {
                    mark(&mut s, &format!("tick {tick}"));
                }
            }
        }
    }

    #[test]
    fn an_appending_batch_looks_for_no_row_it_has() {
        let (mut s, tx) = space(RowOrder::Received, 2, 10_000);
        for (i, tx) in tx.iter().enumerate() {
            feed(tx, i, i + 500);
        }
        s.pump();
        let sp = s.build(8, 2).unwrap();
        mark(&mut s, "first");
        s.break_rows(&sp);
        // The next batch: no row moves, the Breaks above the newest lines are placed.
        for (i, tx) in tx.iter().enumerate() {
            feed(tx, 500 + i, 503 + i);
        }
        s.pump();
        let p = s.prepare(8, 2).unwrap();
        assert!(!s.rows_move(&p), "only appended");
        let sp = s.commit(p).unwrap();
        looked::take();
        let rows = s.break_rows(&sp);
        // The Breaks that waited at the end are looked for in the new rows only.
        assert!(looked::take() <= 6);
        assert_eq!(rows, scanned(&s, &sp));
        // A batch with nothing to place looks at no row at all.
        for tx in &tx {
            feed(tx, 600, 603);
        }
        s.pump();
        let sp = s.build(8, 2).unwrap();
        looked::take();
        let rows = s.break_rows(&sp);
        assert_eq!(looked::take(), 0);
        assert_eq!(rows, scanned(&s, &sp));
        // Rows that may move are told so.
        s.force_rebuild();
        let p = s.prepare(8, 2).unwrap();
        assert!(s.rows_move(&p));
    }
}
