//! Counts of a pattern over a set of rows, and walking its lines (design D4,
//! D5, D7, change `line-patterns`). Everything here is a Roaring AND and a
//! walk over row numbers and times: no text is read.

use crate::row_set::RowSet;

/// Columns of a sparkline.
pub const SPARK: usize = 32;

/// The time the counted rows span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSpan {
    pub from: f64,
    pub to: f64,
}

/// The earliest and latest time among `rows`, when any has one.
pub fn time_span(rows: &RowSet, time_of: impl Fn(usize) -> Option<f64>) -> Option<TimeSpan> {
    let mut span: Option<TimeSpan> = None;
    for row in rows.iter() {
        let Some(t) = time_of(row).filter(|t| t.is_finite()) else { continue };
        span = Some(match span {
            None => TimeSpan { from: t, to: t },
            Some(s) => TimeSpan { from: s.from.min(t), to: s.to.max(t) },
        });
    }
    span
}

/// What a pattern's lines amount to in the counted rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Counted {
    pub count: usize,
    /// The first and last row of the pattern among the counted rows.
    pub first: Option<usize>,
    pub last: Option<usize>,
    /// Lines per bucket over the time span of the counted rows (by row
    /// position without timestamps).
    pub spark: [u32; SPARK],
}

impl Counted {
    /// The share of `total` counted lines this pattern holds, 0..=1.
    pub fn share(&self, total: usize) -> f64 {
        if total == 0 { 0.0 } else { self.count as f64 / total as f64 }
    }

    /// The bars of the sparkline scaled to its own highest column: 0..=1.
    pub fn bars(&self) -> [f32; SPARK] {
        let max = self.spark.iter().copied().max().unwrap_or(0).max(1) as f32;
        self.spark.map(|n| n as f32 / max)
    }
}

/// The column of the sparkline of time `t` in `span`.
pub fn bucket_of_time(t: f64, span: TimeSpan) -> usize {
    let width = span.to - span.from;
    if width <= 0.0 {
        return 0;
    }
    (((t - span.from) / width * SPARK as f64) as usize).min(SPARK - 1)
}

/// The count, first and last row and sparkline of the rows `set` has among
/// `counted`. `span` is the time span of `counted` (`None` when no row has a
/// time: the columns are then by position among the counted rows).
pub fn count(
    set: &RowSet,
    counted: &RowSet,
    span: Option<TimeSpan>,
    time_of: impl Fn(usize) -> Option<f64>,
) -> Counted {
    let inter = set.intersect(counted);
    let mut out = Counted { count: inter.len(), first: inter.first(), last: inter.last(), ..Counted::default() };
    let total = counted.len().max(1);
    for row in inter.iter() {
        let bucket = match span {
            Some(span) => match time_of(row).filter(|t| t.is_finite()) {
                Some(t) => bucket_of_time(t, span),
                None => continue,
            },
            None => (counted.partition_point(row) * SPARK / total).min(SPARK - 1),
        };
        out.spark[bucket] += 1;
    }
    out
}

/// A step to a line of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub row: usize,
    /// Its place among the pattern's lines, from 1, and how many there are:
    /// "k of n".
    pub k: usize,
    pub n: usize,
    /// The step went past the end and came round.
    pub wrapped: bool,
}

/// The lines of one pattern among the counted rows, to walk.
#[derive(Debug, Clone, Default)]
pub struct Walk {
    rows: RowSet,
}

impl Walk {
    pub fn new(set: &RowSet, counted: &RowSet) -> Self {
        Self { rows: set.intersect(counted) }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The `pos`-th line's row, from 0.
    pub fn row_at(&self, pos: usize) -> Option<usize> {
        self.rows.get(pos)
    }

    /// The first line (Go to first, and what selecting a row goes to).
    pub fn first(&self) -> Option<Step> {
        self.at_pos(0, false)
    }

    pub fn last(&self) -> Option<Step> {
        self.at_pos(self.len().checked_sub(1)?, false)
    }

    /// Where `row` is among the lines: "k of n" for the selected row.
    pub fn position_of(&self, row: usize) -> Option<usize> {
        self.rows.binary_search(&row).ok().map(|p| p + 1)
    }

    /// The next line after `row`, wrapping to the first.
    pub fn next_after(&self, row: usize) -> Option<Step> {
        if self.is_empty() {
            return None;
        }
        let pos = self.rows.partition_point(row.saturating_add(1));
        if pos < self.len() { self.at_pos(pos, false) } else { self.at_pos(0, true) }
    }

    /// The line before `row`, wrapping to the last.
    pub fn prev_before(&self, row: usize) -> Option<Step> {
        if self.is_empty() {
            return None;
        }
        match self.rows.partition_point(row) {
            0 => self.at_pos(self.len() - 1, true),
            pos => self.at_pos(pos - 1, false),
        }
    }

    fn at_pos(&self, pos: usize, wrapped: bool) -> Option<Step> {
        Some(Step { row: self.rows.get(pos)?, k: pos + 1, n: self.len(), wrapped })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(rows: &[usize]) -> RowSet {
        rows.iter().copied().collect()
    }

    /// Row `r` happened at second `r` of a day.
    fn secs(r: usize) -> Option<f64> {
        Some(r as f64)
    }

    #[test]
    fn counts_are_taken_over_the_counted_rows_only() {
        let pattern = set(&[1, 3, 5, 7, 9]);
        let counted = set(&[0, 1, 2, 3, 4, 5]);
        let c = count(&pattern, &counted, time_span(&counted, secs), secs);
        assert_eq!((c.count, c.first, c.last), (3, Some(1), Some(5)));
        assert_eq!(c.share(counted.len()), 0.5);
        assert_eq!(c.spark.iter().sum::<u32>(), 3);
    }

    #[test]
    fn a_pattern_with_no_counted_row_is_empty() {
        let c = count(&set(&[10, 11]), &set(&[0, 1]), None, secs);
        assert_eq!((c.count, c.first, c.last), (0, None, None));
    }

    #[test]
    fn the_sparkline_spreads_over_the_span_of_the_counted_rows() {
        let counted: RowSet = (0..64).collect();
        let span = time_span(&counted, secs).unwrap();
        assert_eq!((span.from, span.to), (0.0, 63.0));
        // Lines only at the start and at the end.
        let c = count(&set(&[0, 1, 62, 63]), &counted, Some(span), secs);
        assert_eq!(c.spark[0], 2);
        assert_eq!(c.spark[SPARK - 1], 2);
        assert_eq!(c.spark.iter().sum::<u32>(), 4);
        assert_eq!(c.bars()[0], 1.0);
        assert_eq!(c.bars()[5], 0.0);
    }

    #[test]
    fn without_timestamps_the_columns_are_by_position() {
        let counted: RowSet = (100..164).collect();
        let c = count(&set(&[100, 163]), &counted, None, |_| None);
        assert_eq!(c.spark[0], 1);
        assert_eq!(c.spark[SPARK - 1], 1);
    }

    #[test]
    fn walking_goes_next_previous_and_wraps() {
        let w = Walk::new(&set(&[2, 5, 9]), &(0..20).collect());
        assert_eq!(w.first(), Some(Step { row: 2, k: 1, n: 3, wrapped: false }));
        assert_eq!(w.last().map(|s| s.row), Some(9));
        assert_eq!(w.next_after(2), Some(Step { row: 5, k: 2, n: 3, wrapped: false }));
        assert_eq!(w.next_after(3).map(|s| s.row), Some(5));
        assert_eq!(w.next_after(9), Some(Step { row: 2, k: 1, n: 3, wrapped: true }));
        assert_eq!(w.prev_before(5).map(|s| s.row), Some(2));
        assert_eq!(w.prev_before(2), Some(Step { row: 9, k: 3, n: 3, wrapped: true }));
        assert_eq!(w.prev_before(100).map(|s| s.row), Some(9));
        assert_eq!(w.position_of(5), Some(2));
        assert_eq!(w.position_of(6), None);
    }

    #[test]
    fn a_single_line_wraps_onto_itself() {
        let w = Walk::new(&set(&[4]), &(0..10).collect());
        assert_eq!(w.next_after(4), Some(Step { row: 4, k: 1, n: 1, wrapped: true }));
        assert_eq!(Walk::default().next_after(0), None);
    }

    #[test]
    fn a_three_line_pattern_steps_to_the_second() {
        // The spec's scenario: current line is the first of three, press N.
        let w = Walk::new(&set(&[10, 20, 30]), &(0..40).collect());
        let s = w.next_after(10).unwrap();
        assert_eq!((s.row, s.k, s.n), (20, 2, 3));
    }
}
