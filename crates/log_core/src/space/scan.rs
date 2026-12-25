//! Scanning rows of a Space straight from the byte source, for Search, with progress and cancel.

use super::space::Space;
use crate::index::line_test::LineTest;

impl Space {
    /// Scans `range` of rows directly via `ByteSource` + `LineIndex`, without
    /// touching `RowCache` or `LineParser`. Reports `(done, total)` work units
    /// to `on_progress` and returns `None` if `cancel` is set.
    pub fn scan_rows(
        &self,
        range: std::ops::Range<usize>,
        cancel: &std::sync::atomic::AtomicBool,
        on_progress: &(dyn Fn(usize, usize) + Sync),
        match_line: &(dyn Fn(&str) -> bool + Sync),
    ) -> Option<crate::row_set::RowSet> {
        self.scan_rows_with(range, cancel, on_progress, &LineTest::each(match_line))
    }

    /// `scan_rows`, the lines tested by `test`, which may look for them a block at a time.
    pub(crate) fn scan_rows_with(
        &self,
        range: std::ops::Range<usize>,
        cancel: &std::sync::atomic::AtomicBool,
        on_progress: &(dyn Fn(usize, usize) + Sync),
        test: &LineTest,
    ) -> Option<crate::row_set::RowSet> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let end = range.end.min(self.len());
        if range.start >= end {
            return Some(crate::row_set::RowSet::new());
        }
        let span = end - range.start;
        // Single unmerged file: rows map 1:1 with file lines.
        if self.files.len() == 1
            && self.at(range.start) == Some((0, range.start))
            && self.at(end - 1) == Some((0, end - 1))
        {
            let done = AtomicUsize::new(0);
            let lines = self.files[0].parsed.scan_raw(
                range.start..end,
                cancel,
                &|n| {
                    let d = done.fetch_add(n, Ordering::Relaxed) + n;
                    on_progress(d, span);
                },
                test,
            )?;
            let mut out = crate::row_set::RowSet::from(lines);
            out.optimize();
            return Some(out);
        }
        // Small sub-range on a merged space (e.g. incremental Live tail batch):
        // scan only the referenced rows instead of whole files.
        if span < 4_096 {
            let rows: Vec<usize> = (range.start..end).collect();
            let hits = self.listed(&rows, cancel, on_progress, test)?;
            let mut out = crate::row_set::RowSet::from(hits);
            out.optimize();
            return Some(out);
        }
        // Merged multi-file space: the rows of `range` take, from each file, the
        // lines between the first and the last it holds (rows keep the order of
        // a file's lines). Only those lines are scanned, in raw blocks, into a
        // compact per-file bitset; then the rows of `range` are resolved in parallel.
        let mut first: Vec<usize> = vec![usize::MAX; self.files.len()];
        let mut last: Vec<usize> = vec![0; self.files.len()];
        for row in range.clone() {
            if let Some((f, line)) = self.at(row) {
                first[f] = first[f].min(line);
                last[f] = last[f].max(line);
            }
        }
        let lines_of = |f: usize| if first[f] == usize::MAX { 0..0 } else { first[f]..(last[f] + 1).min(self.files[f].parsed.len()) };
        let file_total: usize = (0..self.files.len()).map(|f| lines_of(f).len()).sum();
        let total_work = (file_total + span).max(1);
        let done = AtomicUsize::new(0);
        // Per file: the bits of its scanned lines, counted from the first of them.
        let mut file_bits: Vec<Vec<u64>> = Vec::with_capacity(self.files.len());
        for (f, file) in self.files.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let lines = lines_of(f);
            let mut bits = vec![0u64; lines.len().div_ceil(64)];
            if lines.is_empty() {
                file_bits.push(bits);
                continue;
            }
            if file.parsed.indexed.is_some() {
                let hits = file.parsed.scan_raw(
                    lines.clone(),
                    cancel,
                    &|n| {
                        let d = done.fetch_add(n, Ordering::Relaxed) + n;
                        on_progress(d, total_work);
                    },
                    test,
                )?;
                for line in hits {
                    let at = line - lines.start;
                    if let Some(word) = bits.get_mut(at / 64) {
                        *word |= 1u64 << (at % 64);
                    }
                }
            } else {
                for l in lines.clone() {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    if file.parsed.line(l).is_some_and(|t| test.text(&t)) {
                        let at = l - lines.start;
                        bits[at / 64] |= 1u64 << (at % 64);
                    }
                }
                let d = done.fetch_add(lines.len(), Ordering::Relaxed) + lines.len();
                on_progress(d, total_work);
            }
            file_bits.push(bits);
        }
        let matched = crate::par::filter_parts(range.start..end, cancel, |part, out| {
            let count = part.len();
            for row in part {
                if let Some((f, line)) = self.at(row) {
                    let at = line.wrapping_sub(first[f]);
                    if file_bits[f].get(at / 64).is_some_and(|w| (w >> (at % 64)) & 1 != 0) {
                        out.push(row);
                    }
                }
            }
            let d = done.fetch_add(count, Ordering::Relaxed) + count;
            on_progress(d, total_work);
        })?;
        let mut out = crate::row_set::RowSet::from(matched);
        out.optimize();
        Some(out)
    }

    /// The rows of `rows` (ascending) the Search matches (e.g. Focus Find), scanned directly via
    /// `ByteSource` + `LineIndex` without touching `RowCache` or `LineParser`.
    pub fn scan_listed(
        &self,
        rows: &[usize],
        cancel: &std::sync::atomic::AtomicBool,
        on_progress: &(dyn Fn(usize, usize) + Sync),
        search: &crate::search::Compiled,
    ) -> Option<Vec<usize>> {
        let line = |l: &str| search.is_match(l);
        self.listed(rows, cancel, on_progress, &LineTest::search(&line, search))
    }

    fn listed(
        &self,
        rows: &[usize],
        cancel: &std::sync::atomic::AtomicBool,
        on_progress: &(dyn Fn(usize, usize) + Sync),
        test: &LineTest,
    ) -> Option<Vec<usize>> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        if rows.is_empty() {
            return Some(Vec::new());
        }
        let mut per_file: Vec<Vec<(usize, usize)>> = vec![Vec::new(); self.files.len()];
        for &row in rows {
            if let Some((f, line)) = self.at(row) {
                per_file[f].push((line, row));
            }
        }
        let total = rows.len().max(1);
        let done = AtomicUsize::new(0);
        let mut matched: Vec<usize> = Vec::new();
        for (f, mut pairs) in per_file.into_iter().enumerate() {
            if pairs.is_empty() {
                continue;
            }
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            pairs.sort_unstable_by_key(|&(line, row)| (line, row));
            let file = &self.files[f];
            if file.parsed.indexed.is_some() {
                let mut lines: Vec<usize> = Vec::with_capacity(pairs.len());
                for &(line, _) in &pairs {
                    if lines.last() != Some(&line) {
                        lines.push(line);
                    }
                }
                let hit_lines = file.parsed.scan_selected_raw(
                    &lines,
                    cancel,
                    &|n| {
                        let d = done.fetch_add(n, Ordering::Relaxed) + n;
                        on_progress(d, total);
                    },
                    test,
                )?;
                let mut hi = 0usize;
                for &(line, row) in &pairs {
                    while hi < hit_lines.len() && hit_lines[hi] < line {
                        hi += 1;
                    }
                    if hi < hit_lines.len() && hit_lines[hi] == line {
                        matched.push(row);
                    }
                }
            } else {
                for &(line, row) in &pairs {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    if file.parsed.line(line).is_some_and(|t| test.text(&t)) {
                        matched.push(row);
                    }
                }
                let d = done.fetch_add(pairs.len(), Ordering::Relaxed) + pairs.len();
                on_progress(d, total);
            }
        }
        matched.sort_unstable();
        Some(matched)
    }
}
