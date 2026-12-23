//! Held: the rows of many lines at once, and of the Breaks.
//!
//! A build that only added lines keeps the rows there were (the same
//! `Space::lineage`), so what was found holds. One that merged lines in above
//! the end keeps those before them (`Space::rows_shared_with`): what was found
//! there holds, and the rest is looked for from there on. Else rows moved, and
//! every line asked for is found in one pass over the rows, not one pass each.

use super::space::{LiveSpace, Prepared};
use crate::space::Space;
use std::collections::{BTreeMap, HashMap, HashSet};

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
    /// came since the last call, or found at a row that moved since, is looked
    /// for only in the rows that came or moved.
    fn place(&mut self, live: &LiveSpace, space: &Space) {
        let mut moved = HashSet::new();
        if self.lineage != Some(space.lineage()) {
            match self.lineage.and_then(|was| space.rows_shared_with(was)) {
                Some(n) => {
                    self.rows = n.min(self.rows);
                    let stand = self.rows;
                    self.found.retain(|&key, &mut row| row < stand || {
                        moved.insert(key);
                        false
                    });
                    self.lineage = Some(space.lineage());
                }
                None => *self = Self { lineage: Some(space.lineage()), ..Self::default() },
            }
        }
        if self.rows > space.len() {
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
                if moved.contains(&(i, pos)) || self.lines.get(i).is_some_and(|&n| pos >= n) { after.push((i, pos)) } else { above.push((i, pos)) }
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

    /// How many of the first rows of the last build stay where they are when
    /// `p` is taken in: the lines on them keep their rows.
    pub fn rows_stand(&self, p: &Prepared) -> usize {
        self.built.as_ref().map_or(0, |b| p.space.rows_shared_with(b.lineage()).unwrap_or(0).min(b.len()))
    }

    /// The rows of the last build (or of file `part` alone) of those of
    /// `lines` (as [`Self::row_held`] takes them) still held, found in one
    /// pass over the rows.
    pub fn rows_held_of(&self, lines: &[(usize, i64)], part: Option<usize>) -> HashMap<(usize, i64), usize> {
        if part.is_none() {
            return self.rows_held_from(lines, 0);
        }
        if self.built.is_none() {
            return HashMap::new();
        }
        lines.iter().filter_map(|&(i, seq)| Some(((i, seq), self.line_held(i, seq)?))).collect()
    }

    /// [`Self::rows_held_of`] the Log Space for lines known to be on row
    /// `from` or after it ([`Self::rows_stand`]): only those rows are read.
    pub fn rows_held_from(&self, lines: &[(usize, i64)], from: usize) -> HashMap<(usize, i64), usize> {
        let Some(space) = self.built.as_ref() else { return HashMap::new() };
        let held: Vec<((usize, i64), (usize, usize))> = lines.iter().filter_map(|&(i, seq)| Some(((i, seq), (i, self.line_held(i, seq)?)))).collect();
        let wanted: Vec<(usize, usize)> = held.iter().map(|h| h.1).collect();
        let rows = space.rows_of(&wanted, from);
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

    /// Lines `from..to`, one a millisecond: the times only rise.
    fn feed_ms(tx: &Tx, from: usize, to: usize) {
        let lines = (from..to).map(|n| format!("2026-12-08 10:{:02}:{:02}.{:03} INFO line {n}", n / 60_000 % 60, n / 1000 % 60, n % 1000)).collect();
        tx.try_send(SourceEvent::Append { lines, bytes: vec![], streams: None, arrival_ms: None }).unwrap();
    }

    #[test]
    fn late_batches_give_marks_and_breaks_the_rows_a_scan_gives() {
        let (mut s, tx) = space(RowOrder::Time, 2, 100_000);
        // The second file is behind: each of its batches merges in above the end.
        let (mut at, mut behind) = (3000, 2900);
        feed_ms(&tx[0], 0, at);
        feed_ms(&tx[1], 0, behind);
        s.pump();
        let mut sp = s.build(8, 2).unwrap();
        mark(&mut s, "first");
        s.break_rows(&sp);
        let mut marked: Vec<usize> = (0..sp.len()).step_by(97).chain(sp.len() - 150..sp.len()).collect();
        let mut merged = 0;
        for k in 0..25 {
            let (more, late) = (1 + k * 7 % 23, 1 + k * 11 % 19);
            feed_ms(&tx[0], at, at + more);
            feed_ms(&tx[1], behind, behind + late);
            (at, behind) = (at + more, behind + late);
            s.pump();
            let old = sp.len();
            let lines: Vec<(usize, i64)> = marked.iter().filter_map(|&r| s.line_at(r, None).map(|l| (l.0, l.1))).collect();
            assert_eq!(lines.len(), marked.len());
            let p = s.prepare(8, 2).unwrap();
            let stand = s.rows_stand(&p);
            sp = s.commit(p).unwrap();
            merged += usize::from(stand < old);
            let moved: Vec<(usize, i64)> = marked.iter().zip(&lines).filter(|m| *m.0 >= stand).map(|m| *m.1).collect();
            looked::take();
            let found = s.rows_held_from(&moved, stand);
            assert!(looked::take() <= sp.len() - stand, "batch {k}: read above row {stand}");
            assert_eq!(found, s.rows_held_of(&moved, None), "batch {k}");
            for (&row, &(i, seq)) in marked.iter().zip(&lines) {
                let now = if row < stand { row } else { found[&(i, seq)] };
                assert_eq!(s.row_held(i, seq, None), Some(now), "batch {k} row {row}");
            }
            marked = lines.iter().filter_map(|&(i, seq)| s.row_held(i, seq, None)).collect();
            looked::take();
            let breaks = s.break_rows(&sp);
            let read = looked::take();
            // Right after `mark`, its Break in the middle is looked for in all rows.
            if k % 6 != 1 {
                assert!(read <= sp.len() - stand, "batch {k}: {read} rows read for the Breaks, {stand} stand");
            }
            assert_eq!(breaks, scanned(&s, &sp), "batch {k}");
            if k % 6 == 0 {
                mark(&mut s, &format!("batch {k}"));
            }
        }
        assert!(merged > 15, "{merged} batches merged rows");
    }
}
