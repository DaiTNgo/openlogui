//! Lists the Assembler shares with the snapshots it publishes (change
//! `reader-plugins`, design decision 9): kept in chunks behind `Arc`s, so a
//! snapshot is a copy of the chunk list only, and a change copies only the
//! chunk it touches, and only while a snapshot still holds it.

use std::sync::Arc;

/// Items in a chunk.
const CHUNK: usize = 4096;

/// A list grown at its end, whose items can be replaced.
#[derive(Debug, Clone)]
pub struct PVec<T> {
    chunks: Vec<Arc<Vec<T>>>,
    len: usize,
}

impl<T> Default for PVec<T> {
    fn default() -> Self {
        PVec { chunks: Vec::new(), len: 0 }
    }
}

impl<T: Clone> PVec<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        self.chunks.get(i / CHUNK)?.get(i % CHUNK)
    }

    pub fn push(&mut self, v: T) {
        if self.len % CHUNK == 0 {
            self.chunks.push(Arc::new(Vec::with_capacity(CHUNK)));
        }
        Arc::make_mut(self.chunks.last_mut().expect("a chunk")).push(v);
        self.len += 1;
    }

    /// Replaces item `i`; nothing when there is none.
    pub fn set(&mut self, i: usize, v: T) {
        if i < self.len {
            Arc::make_mut(&mut self.chunks[i / CHUNK])[i % CHUNK] = v;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.chunks.iter().flat_map(|c| c.iter())
    }
}

/// The lines of one record of a Source File, as the Assembler finds a line
/// again: the record's first line and line count, its trace's number, and
/// the item (a span's store number, or a log record's number with the top
/// bit set).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub line: u64,
    pub count: u32,
    pub trace: u32,
    pub item: u32,
}

impl LineRange {
    pub fn last(&self) -> u64 {
        self.line + self.count.max(1) as u64 - 1
    }
}

/// The records of one Source File by their first line, in line order, those
/// of one line in the order they were added: a line is found by the entries
/// with the greatest first line not past it, then checked to be in their
/// range (design decision 6).
#[derive(Debug, Clone, Default)]
pub struct LineRanges {
    /// Sorted by line, none empty; each chunk's lines come before the next's
    /// (the records of one line may run on from one chunk into the next).
    chunks: Vec<Arc<Vec<LineRange>>>,
}

impl LineRanges {
    /// Adds a record, after any already at its line.
    pub fn insert(&mut self, r: LineRange) {
        // Lines mostly come in order: add at the end then.
        if let Some(last) = self.chunks.last_mut() {
            if last.last().is_some_and(|l| l.line <= r.line) {
                if last.len() < CHUNK {
                    Arc::make_mut(last).push(r);
                } else {
                    self.chunks.push(Arc::new(vec![r]));
                }
                return;
            }
        } else {
            self.chunks.push(Arc::new(vec![r]));
            return;
        }
        let c = self.chunks.partition_point(|c| c[0].line <= r.line).saturating_sub(1);
        let chunk = Arc::make_mut(&mut self.chunks[c]);
        let i = chunk.partition_point(|l| l.line <= r.line);
        chunk.insert(i, r);
        if chunk.len() > 2 * CHUNK {
            let rest = chunk.split_off(CHUNK);
            self.chunks.insert(c + 1, Arc::new(rest));
        }
    }

    /// The first chunk that may hold a record at `line` or later.
    fn chunk_from(&self, line: u64) -> usize {
        self.chunks.partition_point(|c| c.last().is_some_and(|l| l.line < line))
    }

    /// Gives the record of `r`'s item already at `r.line` the line count of
    /// `r`; false when there is none. Looks through the records of that line.
    pub fn update(&mut self, r: LineRange) -> bool {
        for c in self.chunk_from(r.line)..self.chunks.len() {
            let chunk = &self.chunks[c];
            if chunk[0].line > r.line {
                break;
            }
            let from = chunk.partition_point(|l| l.line < r.line);
            let found = chunk[from..].iter().take_while(|l| l.line == r.line).position(|l| l.trace == r.trace && l.item == r.item);
            if let Some(i) = found {
                if chunk[from + i].count != r.count {
                    Arc::make_mut(&mut self.chunks[c])[from + i].count = r.count;
                }
                return true;
            }
        }
        false
    }

    /// The record added last at first line `line`.
    pub fn last_at(&self, line: u64) -> Option<&LineRange> {
        let c = self.chunks.partition_point(|c| c[0].line <= line).checked_sub(1)?;
        let chunk = &self.chunks[c];
        let i = chunk.partition_point(|l| l.line <= line).checked_sub(1)?;
        Some(&chunk[i]).filter(|r| r.line == line)
    }

    /// The records whose lines hold `line`, in the order they were added:
    /// those of the nearest first line not past it.
    pub fn holding(&self, line: u64) -> impl Iterator<Item = &LineRange> {
        let end = self.chunks.partition_point(|c| c[0].line <= line);
        let first = end.checked_sub(1).and_then(|c| {
            let chunk = &self.chunks[c];
            Some(chunk[chunk.partition_point(|l| l.line <= line).checked_sub(1)?].line)
        });
        let chunks = match first {
            Some(first) => &self.chunks[self.chunk_from(first)..end],
            None => &[],
        };
        let first = first.unwrap_or(0);
        chunks
            .iter()
            .flat_map(move |c| c[c.partition_point(|l| l.line < first)..c.partition_point(|l| l.line <= first)].iter())
            .filter(move |r| line <= r.last())
    }

    /// The first record whose lines hold `line`.
    pub fn find(&self, line: u64) -> Option<&LineRange> {
        self.holding(line).next()
    }

    pub fn len(&self) -> usize {
        self.chunks.iter().map(|c| c.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(line: u64, count: u32, item: u32) -> LineRange {
        LineRange { line, count, trace: 0, item }
    }

    fn items(l: &LineRanges, line: u64) -> Vec<u32> {
        l.holding(line).map(|r| r.item).collect()
    }

    #[test]
    fn every_record_of_a_line_is_kept_in_the_order_added() {
        let mut l = LineRanges::default();
        l.insert(r(5, 1, 0));
        l.insert(r(5, 1, 1));
        l.insert(r(9, 1, 2));
        // Out of order: after the others of its line.
        l.insert(r(5, 1, 3));
        l.insert(r(1, 1, 4));
        assert_eq!(items(&l, 5), [0, 1, 3]);
        assert_eq!(items(&l, 9), [2]);
        assert_eq!(items(&l, 1), [4]);
        assert!(items(&l, 0).is_empty() && items(&l, 6).is_empty());
        assert_eq!(l.find(5).map(|r| r.item), Some(0));
        assert_eq!(l.last_at(5).map(|r| r.item), Some(3));
        assert_eq!(l.last_at(6), None);
        assert_eq!(l.len(), 5);
    }

    #[test]
    fn a_line_with_more_records_than_a_chunk() {
        let mut l = LineRanges::default();
        l.insert(r(1, 1, 0));
        let n = 3 * CHUNK as u32;
        for i in 0..n {
            l.insert(r(2, 1, i + 1));
        }
        l.insert(r(3, 1, n + 1));
        assert!(items(&l, 2).into_iter().eq(1..=n));
        // Added later, out of order, at the end of a line that runs over chunks.
        l.insert(r(2, 1, n + 2));
        assert_eq!(items(&l, 2).len(), n as usize + 1);
        assert_eq!(items(&l, 2).last(), Some(&(n + 2)));
        assert!(l.update(r(2, 4, 1)), "the first record of the line, chunks back");
        assert_eq!(l.find(2).map(|r| r.count), Some(4));
        assert!(!l.update(r(2, 1, n + 9)));
        assert_eq!(items(&l, 1), [0]);
        assert_eq!(items(&l, 3), [n + 1]);
    }

    #[test]
    fn many_lines_out_of_order_keep_each_line_whole() {
        let mut l = LineRanges::default();
        let lines = 3 * CHUNK as u64;
        l.insert(r(lines, 1, 0));
        for line in 0..lines {
            l.insert(r(line, 1, 1));
            l.insert(r(line, 1, 2));
        }
        assert!((0..lines).all(|line| items(&l, line) == [1, 2]));
    }
}
