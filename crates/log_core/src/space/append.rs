//! Appending the lines a file grew by.

use crate::space::reading::Stats;
use crate::space::Skew;
use crate::space::own_time_of;
use crate::row_order::RowOrder;
use std::sync::Arc;
use std::sync::OnceLock;
use super::levels::Levels;
use super::peaks::{Peaks, UNTIMED};
use super::space::{ANCESTORS, LINEAGE};
use super::space::Space;
use super::space::SpaceFile;

/// Rows taken off the end and merged again that are never too many; past
/// this and a quarter of the rows, a build from scratch is as good.
const MERGE_ALWAYS: usize = 1024;

impl Space {
    /// The space with the lines its files took since it was made: file `i`
    /// had `had[i]` lines then. In Row Order Time the new rows are merged
    /// into the rows from the first new line's place on; the rows before it
    /// stay where they are and are not looked at again. When that moved a
    /// row, the space has a new lineage and [`Space::rows_shared_with`] says
    /// how many rows stand. `None` when only a build from scratch places the
    /// lines, or is as good: more than a quarter of the rows (and more than
    /// [`MERGE_ALWAYS`]) would be merged again, the first row would move,
    /// lines that had no time got one, or the files' columns changed.
    /// (Row Order Time; [`Space::appended_in`] for the others.)
    pub fn appended(&self, had: &[usize]) -> Option<Self> {
        self.appended_in(had, RowOrder::Time)
    }

    /// [`Space::appended`] for a space in Row Order `order`; `None` when this
    /// space is in another (a space of one file has one order: its lines).
    /// - Received: the lines of the tick are sorted by their own time, with no
    ///   Clock Offset (`sort_tick`), and added at the end with no check of the
    ///   time of the last row. `None` only when a file shrank.
    /// - Time: as `appended`.
    /// - File: a file's new lines follow its block, so only the last file with
    ///   lines can grow; `None` otherwise.
    /// - Auto: `None` for several files.
    pub fn appended_in(&self, had: &[usize], order: RowOrder) -> Option<Self> {
        let many = self.files.len() > 1;
        if many && order != self.order {
            return None;
        }
        // How many lines the files took; a file that has fewer than it had was rewritten.
        let mut grew = 0;
        for (i, f) in self.files.iter().enumerate() {
            let from = *had.get(i)?;
            let to = f.parsed.len();
            if to < from {
                return None;
            }
            grew += to - from;
        }
        if grew == 0 {
            return None;
        }
        // The new rows, as (file, line), in the order they go.
        let new: Vec<(usize, usize)> = match order {
            RowOrder::Received if many => {
                let new = Self::sort_tick(&self.files, had);
                if new.len() != grew {
                    return None;
                }
                new
            }
            RowOrder::File if many => {
                // The only file that took lines, and no file after it has any.
                let mut grown = self.files.iter().enumerate().filter(|(i, f)| f.parsed.len() > had[*i]).map(|(i, _)| i);
                let (Some(last), None) = (grown.next(), grown.next()) else { return None };
                if self.files[last + 1..].iter().any(|f| f.parsed.len() > 0) {
                    return None;
                }
                (had[last]..self.files[last].parsed.len()).map(|line| (last, line)).collect()
            }
            _ if many => return self.merged_by_time(had),
            // One file: its lines, in order.
            _ => (had[0]..self.files[0].parsed.len()).map(|line| (0, line)).collect(),
        };
        self.extended(had, new)
    }

    /// `appended` for several files in Row Order Time: the lines since file
    /// `i` had `had[i]`, merged into the rows from the first one's place on.
    /// Costs the new lines and the rows they go among, not the rows held.
    fn merged_by_time(&self, had: &[usize]) -> Option<Self> {
        let before = self.len();
        if !self.peaked() || self.peaks.rows.len() != before {
            return None;
        }
        // (peak, file, line) of each new line: the order of the merge (`peaks`).
        let mut new: Vec<(i64, usize, usize)> = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            let Some(indexed) = f.parsed.indexed.as_ref() else { continue };
            let mut peak = self.peaks.files.get(i).copied().unwrap_or(i64::MIN);
            for line in had[i]..f.parsed.len() {
                let meta = indexed.meta(line)?;
                if meta.parent_dist == 0 {
                    let at = self.merge_time(i, &meta);
                    // The file had no time and has one now: its lines before take it, and move.
                    if peak == UNTIMED && at != UNTIMED {
                        return None;
                    }
                    peak = peak.max(at);
                }
                // A Continuation Line goes with its Parent Line.
                new.push((peak, i, line));
            }
        }
        new.sort_unstable();
        let &(peak, file, _) = new.first()?;
        // The rows before the first new line: those not after it.
        let (mut lo, mut hi) = (0, before);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if (*self.peaks.rows.get(mid)?, self.view.get(mid)?.0) <= (peak, file) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let cut = lo;
        let overlap = before - cut;
        // With the first row moved, what is kept of the first row (the day a time is read on) may change.
        if overlap > 0 && (cut == 0 || overlap > (before / 4).max(MERGE_ALWAYS)) {
            return None;
        }
        let mut rows = Vec::with_capacity(overlap + new.len());
        let mut next = 0;
        for row in cut..before {
            let (f, line) = self.view.get(row)?;
            let key = (*self.peaks.rows.get(row)?, f, line);
            while next < new.len() && new[next] < key {
                rows.push((new[next].1, new[next].2));
                next += 1;
            }
            rows.push((f, line));
        }
        rows.extend(new[next..].iter().map(|&(_, f, line)| (f, line)));
        self.placed(had, cut, rows)
    }

    /// The space with `new` (each as (file, line in it)) added after the rows
    /// there are, as the rows of the files that took lines since file `i` had
    /// `had[i]` lines. Only those are placed and counted, so it costs what
    /// the batch does, not what the space holds. The caller says where the
    /// rows go (a Live Log Space in File order or in Received over several
    /// ticks: `LiveSpace::plan`); the result is the space a build from
    /// scratch over the same rows makes. `None` when a file shrank, `new` is
    /// empty or the Filter index cannot take them.
    pub fn extended(&self, had: &[usize], new: Vec<(usize, usize)>) -> Option<Self> {
        for (i, f) in self.files.iter().enumerate() {
            if f.parsed.len() < *had.get(i)? {
                return None;
            }
        }
        if new.is_empty() {
            return None;
        }
        self.placed(had, self.len(), new)
    }

    /// The space with its rows before `cut`, then `rows`: the rows it had
    /// from `cut` on and the new lines since file `i` had `had[i]`, in order.
    /// Only `rows` are placed and counted.
    fn placed(&self, had: &[usize], cut: usize, rows: Vec<(usize, usize)>) -> Option<Self> {
        use crate::filter_index::ViewIndex;
        let moved = cut < self.len();
        let mut view = self.view.clone();
        view.rows.truncate(cut);
        view.rows.extend(rows.iter().map(|&(f, line)| crate::index::view_rows::pack(f, line)).collect());
        let index = match &self.index {
            // Only the columns the new lines changed are added up again;
            // the others are shared with this build's.
            ViewIndex::Space(sp) => ViewIndex::Space(Arc::new(sp.appended(&view.rows, cut, vec![false; self.files.len()])?)),
            _ => return None,
        };
        // Rows moved: a new lineage, which shares rows `..cut` with this one and what this one shared.
        let (lineage, ancestors) = if moved {
            let mut ancestors = vec![(self.lineage, cut)];
            ancestors.extend(self.ancestors.iter().take(ANCESTORS - 1).map(|&(l, n)| (l, n.min(cut))));
            (LINEAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed), Arc::new(ancestors))
        } else {
            (self.lineage, self.ancestors.clone())
        };
        let files = self.files.iter().map(SpaceFile::again).collect::<Vec<_>>();
        // A file shown alone that was made: its new lines added too (the
        // same when it has none), so it is not made and counted again. One
        // read again with its own Log Format (`alone_formats`) is not: it
        // was read from the file as it was, so it is read again when asked.
        let alone = self
            .alone
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let next = OnceLock::new();
                if let Some(one) = cell.get().filter(|_| !self.alone_is_read_again(i)) {
                    let grown = if had.get(i) == Some(&self.files[i].line_count()) { Some(one.clone()) } else { one.appended_in(&had[i..=i], one.order).map(Arc::new) };
                    if let Some(s) = grown {
                        let _ = next.set(s);
                    }
                }
                next
            })
            .collect();
        let mut out = Self {
            name: self.name.clone(),
            files,
            view,
            parsed: self.parsed.clone(),
            index,
            stats: Stats::default(),
            buckets: self.buckets,
            labels: self.labels,
            alone,
            alone_formats: self.alone_formats.clone(),
            levels: Levels::default(),
            lineage,
            ancestors,
            peaks: Peaks::default(),
            widest: 0,
            sampled: None,
            reading: self.reading.clone(),
            order: self.order,
            skew: Skew::default(),
        };
        // Skew is kept only outside Row Order Time, where no row moves.
        let (mut levels, mut skew) = (self.levels.clone(), self.skew.clone());
        let mut stats = self.stats.clone();
        if moved {
            let [errors, warns] = self.levels.before(cut);
            (stats.errors, stats.warns) = (errors as usize, warns as usize);
        }
        out.stats = out.count(cut, stats, &mut levels, &mut skew);
        out.levels = levels;
        out.skew = skew;
        let mut peaks = self.peaks.clone();
        peaks.rows.truncate(cut);
        out.track_peaks(&mut peaks);
        out.peaks = peaks;
        // Only the new lines are looked at.
        out.widest = self.widest.max(out.widest_from(had));
        Some(out)
    }

    /// The lines `files` took since file `i` had `had[i]` lines, as (file,
    /// line in it) in the order Received adds them (a tick of a Live Log
    /// Space): by their own time, with no Clock Offset, then by file, then by
    /// line. A line with no time of its own goes right after the line it
    /// continues. One whose Parent Line came in an earlier tick (or that has
    /// none) is kept in line order after the last line of its file in the
    /// tick, and a file with no line of its own time in the tick puts them
    /// last of all.
    pub fn sort_tick(files: &[SpaceFile], had: &[usize]) -> Vec<(usize, usize)> {
        /// A line with a time of its own and the lines that follow it without one.
        struct Unit {
            at: i64,
            file: usize,
            lines: std::ops::Range<usize>,
        }
        let mut units: Vec<Unit> = Vec::new();
        let mut orphans: Vec<Vec<usize>> = vec![Vec::new(); files.len()];
        for (i, f) in files.iter().enumerate() {
            let Some(indexed) = f.parsed.indexed.as_ref() else { continue };
            let mut open = false;
            for line in had.get(i).copied().unwrap_or(0)..f.parsed.len() {
                let Some(m) = indexed.meta(line) else { break };
                if let Some(at) = own_time_of(&m) {
                    units.push(Unit { at, file: i, lines: line..line + 1 });
                    open = true;
                } else if open {
                    if let Some(unit) = units.last_mut() {
                        unit.lines.end = line + 1;
                    }
                } else {
                    orphans[i].push(line);
                }
            }
        }
        units.sort_by(|a, b| a.at.cmp(&b.at).then(a.file.cmp(&b.file)).then(a.lines.start.cmp(&b.lines.start)));
        let mut last_of: Vec<Option<usize>> = vec![None; files.len()];
        for (k, u) in units.iter().enumerate() {
            last_of[u.file] = Some(k);
        }
        let mut out = Vec::with_capacity(units.iter().map(|u| u.lines.len()).sum::<usize>() + orphans.iter().map(Vec::len).sum::<usize>());
        for (k, u) in units.iter().enumerate() {
            out.extend(u.lines.clone().map(|line| (u.file, line)));
            if last_of[u.file] == Some(k) {
                out.extend(std::mem::take(&mut orphans[u.file]).into_iter().map(|line| (u.file, line)));
            }
        }
        for (i, lines) in orphans.into_iter().enumerate() {
            out.extend(lines.into_iter().map(|line| (i, line)));
        }
        out
    }
}
