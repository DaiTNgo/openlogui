//! Time of a row: card spans, skew and the rows around a time.

use crate::space::reading::GoTo;
use crate::space::own_time_of;
use crate::row_order::RowOrder;
use super::space::Space;

impl Space {
    /// The Δt of a Bookmark's card: between the earliest and the latest
    /// timestamp of `rows`, when two lines of them or more have one (a
    /// Continuation Line goes by its Parent Line's, so a Parent Line and its
    /// Continuation Lines count once). None otherwise.
    pub fn card_span(&self, rows: &[usize]) -> Option<crate::duration_fmt::Span> {
        let mut timed: Vec<(usize, i64)> = rows.iter().filter_map(|&r| self.timed_row(r).and_then(|t| Some((t, self.own_time(t)?)))).collect();
        timed.sort_unstable();
        timed.dedup_by_key(|(t, _)| *t);
        if timed.len() < 2 {
            return None;
        }
        let lo = timed.iter().map(|(_, t)| *t).min()?;
        let hi = timed.iter().map(|(_, t)| *t).max()?;
        Some(crate::duration_fmt::Span::between(lo, hi))
    }

    /// Row `n`'s own timestamp (µs) from the Line Index, when the line has
    /// one (a Continuation Line has none of its own). The adjusted time: the
    /// time in the file plus its file's Clock Offset, which Time Delta and
    /// the gaps between rows go by.
    pub fn own_time(&self, n: usize) -> Option<i64> {
        let (f, line) = self.at(n)?;
        let m = self.files[f].parsed.indexed.as_ref()?.meta(line)?;
        (m.flags & crate::index::meta::flags::OWN_TS != 0).then_some(m.ts_us.saturating_add(self.offset_of(f)))
    }

    /// File `file`'s Clock Offset in µs (0 for a file that has none, or no
    /// such file, or when the rows are not in Row Order Time): the time of its
    /// rows is the time in the file plus this. The offset set on the file is
    /// kept for when the space is in Time again.
    pub fn offset_us(&self, file: usize) -> i64 {
        self.offset_of(file)
    }

    pub(super) fn offset_of(&self, file: usize) -> i64 {
        if self.order.is_time() { self.files.get(file).map_or(0, |f| f.offset_us) } else { 0 }
    }

    /// How the rows are ordered.
    pub fn row_order(&self) -> RowOrder {
        self.order
    }

    /// Whether the times of the rows go the way the rows do, so a time can be
    /// found by halves: Time always, a space of one file (its lines) unless a
    /// line of it is several rows, and the others when no row is earlier than
    /// the one above and the rows with no time come last.
    pub fn in_time_order(&self) -> bool {
        !self.skewed() || self.skew.ordered
    }

    /// Whether the rows may be out of time order, and the space keeps what
    /// says so ([`Skew`]): not in Time, and of more than one file; or of one
    /// file with lines that are several rows, whose records are often out of
    /// order (a stretch for each resource).
    pub(super) fn skewed(&self) -> bool {
        match &self.files[..] {
            [file] => file.parsed.indexed.as_ref().is_some_and(|i| i.has_records()),
            files => !self.order.is_time() && files.len() > 1,
        }
    }

    /// How much earlier (seconds) row `row`'s own time is than the newest own
    /// time above it, when it is a Late Line: it has a time of its own (not a
    /// Continuation Line) that is below one above it. None for any other row,
    /// for every row in Time, and in a space of one file (its rows are its lines).
    pub fn late(&self, row: usize) -> Option<f64> {
        if self.files.len() < 2 || !self.skewed() {
            return None;
        }
        let (f, line) = self.at(row)?;
        let m = self.files.get(f)?.parsed.indexed.as_ref()?.meta(line)?;
        let own = own_time_of(&m)?;
        let above = *self.skew.above.get(row)?;
        (own < above).then(|| above.saturating_sub(own) as f64 / 1e6)
    }

    /// The row whose timestamp row `n` goes by: itself when it has one, its
    /// Parent Line's row when it is a Continuation Line; None when neither
    /// has a timestamp.
    pub fn timed_row(&self, n: usize) -> Option<usize> {
        if self.own_time(n).is_some() {
            return Some(n);
        }
        let (f, line) = self.at(n)?;
        let parent = self.files[f].parsed.indexed.as_ref()?.meta(line)?.parent_of(line)?;
        let row = self.row_of(f, parent)?;
        self.own_time(row).map(|_| row)
    }

    /// The rows of row `n`'s block, in order: its Parent Line (itself when it
    /// is no Continuation Line) and every Continuation Line of it that is
    /// shown, at most `max`. Just `n` when the block is longer and `n` is
    /// past the first `max`, or when the file has no Line Index.
    pub fn block(&self, n: usize, max: usize) -> Vec<usize> {
        let Some((f, line)) = self.at(n) else { return Vec::new() };
        let Some(ix) = self.files[f].parsed.indexed.as_ref() else { return vec![n] };
        let parent = ix.meta(line).and_then(|m| m.parent_of(line)).unwrap_or(line);
        let mut out = Vec::new();
        let mut l = parent;
        while out.len() < max {
            if l != parent && !ix.meta(l).is_some_and(|m| m.parent_of(l) == Some(parent)) {
                break;
            }
            if let Some(r) = self.row_of(f, l) {
                out.push(r);
            }
            l += 1;
        }
        if out.contains(&n) { out } else { vec![n] }
    }

    /// Row `n`'s MODULE (empty when it has none), read again from its line.
    pub fn module_of(&self, n: usize) -> String {
        let Some((f, line)) = self.at(n) else { return String::new() };
        self.files[f].parsed.entry(line).map(|e| e.tag().to_string()).unwrap_or_default()
    }

    /// Row `n`'s `pid` (empty when its Log Format reads none), read again from its line.
    pub fn pid_of(&self, n: usize) -> String {
        let Some((f, line)) = self.at(n) else { return String::new() };
        let Some(e) = self.files[f].parsed.entry(line) else { return String::new() };
        e.fields().find(|(k, _)| k.as_str() == "pid").map(|(_, v)| v.to_string()).unwrap_or_default()
    }

    /// What the Go to time field holds is a time this space has.
    pub fn has_time(&self, g: GoTo) -> Option<u64> {
        match (g, self.stats.first_ms, self.stats.last_ms) {
            (GoTo::At(t), Some(a), Some(b)) if t >= a && t <= b => Some(t),
            _ => None,
        }
    }
}
