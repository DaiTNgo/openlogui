//! The arithmetic of the overview ruler and its Lens, apart from any view
//! (openspec `ruler-density-and-lens`): how many stretches the ruler has,
//! how dark a stretch is drawn, how rows are counted into stretches, which
//! rows the Lens shows, and which Marker a click is near enough to take.
//!
//! The ruler answers "where should I look", so it draws how much of a thing
//! lies in a stretch (a few steps of darkness), never how many.

use std::ops::Range;

/// A stretch of the ruler is this many pixels tall.
pub const PX_PER_STRETCH: f32 = 2.0;
/// Fewest and most stretches a ruler has, whatever its height.
pub const MIN_STRETCHES: usize = 8;
pub const MAX_STRETCHES: usize = 1024;

/// How many steps of darkness a stretch is drawn in (1 is the palest that
/// still shows, `STEPS` the darkest); 0 is nothing drawn.
pub const STEPS: u8 = 6;

/// The lanes of the ruler, left to right, as `(left, width)` in pixels inside
/// the `size::RULER_W` strip: Highlight, Level, Match, Marker.
pub const LANE_HIGHLIGHT: (f32, f32) = (1.0, 3.0);
pub const LANE_LEVEL: (f32, f32) = (5.0, 4.0);
pub const LANE_MATCH: (f32, f32) = (10.0, 2.0);
pub const LANE_MARKER: (f32, f32) = (12.0, 2.0);
/// A Marker's stripe is at least this tall, and a click this near it takes it.
pub const MARKER_H: f32 = 2.0;
pub const MARKER_SNAP_PX: f32 = 3.0;

/// At most this many Highlight Rules are pinned to the ruler.
pub use crate::hl_rule::MAX_PINNED;

/// How many stretches a ruler `height` pixels tall has.
pub fn stretches_for_height(height: f32) -> usize {
    if !height.is_finite() || height <= 0.0 {
        return MIN_STRETCHES;
    }
    ((height / PX_PER_STRETCH) as usize).clamp(MIN_STRETCHES, MAX_STRETCHES)
}

/// How dark a stretch of `count` rows is drawn, against `max`, the most rows
/// any stretch of its lane holds: 0 for none, else 1..=`STEPS`. A stretch with
/// at least one row is never 0, so a lone error shows faintly beside a
/// cluster. In steps, not a ramp, so a Live batch that adds a few rows leaves
/// most stretches in the step they were in and the lane is not made again.
pub fn step(count: u32, max: u32) -> u8 {
    if count == 0 || max == 0 {
        return 0;
    }
    let count = count.min(max) as u64;
    // Linear in 1..=STEPS, the top step only for the fullest stretch.
    let s = (count * STEPS as u64).div_ceil(max as u64);
    s.clamp(1, STEPS as u64) as u8
}

/// The steps of a whole lane.
pub fn steps_of(counts: &[u32]) -> Vec<u8> {
    let max = counts.iter().copied().max().unwrap_or(0);
    counts.iter().map(|c| step(*c, max)).collect()
}

/// The stretch of `stretches` that row `row` of `rows` is in: `row * stretches / rows`.
pub fn stretch_of(row: usize, rows: usize, stretches: usize) -> usize {
    if rows == 0 || stretches == 0 {
        return 0;
    }
    ((row as u128 * stretches as u128) / rows as u128).min(stretches as u128 - 1) as usize
}

/// The first row of stretch `b` of `stretches` over `range`: the least row `r`
/// (from the start of `range`) with `r * stretches >= b * len`.
pub fn stretch_start(b: usize, range: &Range<usize>, stretches: usize) -> usize {
    let len = range.len();
    if stretches == 0 {
        return range.start;
    }
    range.start + (b * len).div_ceil(stretches).min(len)
}

/// How many of the things before each row there are, per stretch of `range`:
/// `before(r)` is the count of things in rows before `r` (a prefix count: a
/// Search's `RowSet::partition_point`, a level's running total). Reads
/// `before` twice per stretch, not once per row.
pub fn count_by_prefix(range: Range<usize>, stretches: usize, before: impl Fn(usize) -> usize) -> Vec<u32> {
    (0..stretches)
        .map(|b| {
            let (lo, hi) = (stretch_start(b, &range, stretches), stretch_start(b + 1, &range, stretches));
            before(hi).saturating_sub(before(lo)) as u32
        })
        .collect()
}

/// Rows counted into stretches one by one: `rows` are ascending rows of
/// `0..total` (those a Highlight Rule paints, those that pass a Filter).
/// The errors and warns among `rows` (ascending, of a Log Space of `total`
/// rows), in `stretches` equal stretches of it and in all; `level(r)` is 0
/// other, 1 warn, 2 error. For the rows a Filter lets through: reads the level
/// of those rows only (a byte each), once.
/// Rows the ruler's pass-lane counters read (`PassLevels` / `PassHits` / `PaintHits`, from
/// scratch or by `extend`), for the `perf` probe of `log_nsh`. `testing` builds only.
#[cfg(feature = "testing")]
pub mod lane_probe {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static LEVEL_ROWS: AtomicUsize = AtomicUsize::new(0);
    static HIT_ROWS: AtomicUsize = AtomicUsize::new(0);
    pub fn levels(n: usize) {
        LEVEL_ROWS.fetch_add(n, Relaxed);
    }
    pub fn hits(n: usize) {
        HIT_ROWS.fetch_add(n, Relaxed);
    }
    /// (rows the Level lane read, rows the Highlight lane read) since the last call.
    pub fn take() -> (usize, usize) {
        (LEVEL_ROWS.swap(0, Relaxed), HIT_ROWS.swap(0, Relaxed))
    }
}

pub fn count_levels(rows: impl Iterator<Item = usize>, total: usize, stretches: usize, level: impl Fn(usize) -> u8) -> (Vec<[u32; 2]>, [u32; 2]) {
    let mut out = vec![[0u32; 2]; stretches];
    let mut all = [0u32; 2];
    if stretches == 0 {
        return (out, all);
    }
    for r in rows.filter(|r| *r < total) {
        let k = match level(r) {
            2 => 0,
            1 => 1,
            _ => continue,
        };
        out[stretch_of(r, total, stretches)][k] += 1;
        all[k] += 1;
    }
    (out, all)
}

/// The errors and warns among the rows a Filter lets through, kept as the
/// (sorted) rows themselves, so a count over any stretch is two binary
/// searches and a Live batch that adds passing rows adds only those. Equals
/// `count_levels` over the same rows, in any number of stretches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PassLevels {
    /// Passing rows read so far (a prefix of the Filter's rows), and the last of them.
    done: usize,
    last: Option<usize>,
    /// Passing error rows, passing warn rows; ascending.
    levels: [Vec<usize>; 2],
}

impl PassLevels {
    /// Counted from nothing: every row of `rows` below `total`.
    pub fn from_rows(rows: &crate::row_set::RowSet, total: usize, level: impl Fn(usize) -> u8) -> Self {
        let mut out = Self::default();
        out.extend(rows, total, level);
        out
    }

    /// Reads the rows of `rows` after those already counted, when `rows` is
    /// the same set grown at the end (it holds at least as many, and the last
    /// counted row is still at its place); false, and nothing changed, when it
    /// is not: count again with `from_rows`. Rows from `total` on wait for a
    /// later call.
    pub fn extend(&mut self, rows: &crate::row_set::RowSet, total: usize, level: impl Fn(usize) -> u8) -> bool {
        if rows.len() < self.done || (self.done > 0 && rows.get(self.done - 1) != self.last) {
            return false;
        }
        #[cfg(feature = "testing")]
        let before = self.done;
        let out = self.extend_rows(rows, total, level);
        #[cfg(feature = "testing")]
        lane_probe::levels(self.done - before);
        out
    }

    fn extend_rows(&mut self, rows: &crate::row_set::RowSet, total: usize, level: impl Fn(usize) -> u8) -> bool {
        // One walk of the set from the first row not counted (`get(i)` per row is a Roaring select each).
        for (i, r) in (self.done..).zip(rows.iter_from_pos(self.done)) {
            if r >= total {
                break;
            }
            match level(r) {
                2 => self.levels[0].push(r),
                1 => self.levels[1].push(r),
                _ => {}
            }
            self.done = i + 1;
            self.last = Some(r);
        }
        true
    }

    /// Rows from `n` on moved (`Space::rows_shared_with`): their counts go.
    /// `rows` is the set as it is now; below `n` it is the one counted. `n`
    /// is at most the rows of the build counted. `extend` counts the rest.
    pub fn cut(&mut self, rows: &crate::row_set::RowSet, n: usize) {
        for l in &mut self.levels {
            l.truncate(l.partition_point(|&r| r < n));
        }
        self.done = self.done.min(rows.partition_point(n));
        self.last = self.done.checked_sub(1).and_then(|i| rows.get(i));
    }

    /// How many passing rows are counted.
    pub fn done(&self) -> usize {
        self.done
    }

    /// (errors, warns) among the passing rows before row `r`.
    pub fn before(&self, r: usize) -> [usize; 2] {
        [self.levels[0].partition_point(|x| *x < r), self.levels[1].partition_point(|x| *x < r)]
    }

    /// The errors and warns in each of `stretches` stretches of `total` rows, and in all.
    pub fn stretches(&self, total: usize, stretches: usize) -> (Vec<[u32; 2]>, [u32; 2]) {
        let e = count_by_prefix(0..total, stretches, |r| self.before(r)[0]);
        let w = count_by_prefix(0..total, stretches, |r| self.before(r)[1]);
        let all = self.before(total);
        (e.into_iter().zip(w).map(|(e, w)| [e, w]).collect(), [all[0] as u32, all[1] as u32])
    }
}

/// The rows among those a Filter lets through that satisfy `hit` (a pinned
/// Highlight Rule painted them), kept as the (sorted) rows themselves, as
/// `PassLevels` keeps levels: a count over any stretch is two binary searches
/// and a Live batch that adds passing rows adds only those. Equals
/// `count_rows` over the same rows filtered by `hit`, in any number of stretches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PassHits {
    /// Passing rows read so far (a prefix of the Filter's rows), and the last of them.
    done: usize,
    last: Option<usize>,
    hits: Vec<usize>,
}

impl PassHits {
    /// Counted from nothing.
    pub fn from_rows(rows: &crate::row_set::RowSet, total: usize, hit: impl Fn(usize) -> Option<bool>) -> Self {
        let mut out = Self::default();
        out.extend(rows, total, hit);
        out
    }

    /// Reads the rows of `rows` after those already counted, when `rows` is
    /// the same set grown at the end (as `PassLevels::extend`); false, and
    /// nothing changed, when it is not. `hit(r)` is None while row `r` has no
    /// answer yet (its paint is not worked out): that row and those after wait
    /// for a later call. Rows from `total` on wait as well.
    pub fn extend(&mut self, rows: &crate::row_set::RowSet, total: usize, hit: impl Fn(usize) -> Option<bool>) -> bool {
        if rows.len() < self.done || (self.done > 0 && rows.get(self.done - 1) != self.last) {
            return false;
        }
        #[cfg(feature = "testing")]
        let before = self.done;
        let out = self.extend_rows(rows, total, hit);
        #[cfg(feature = "testing")]
        lane_probe::hits(self.done - before);
        out
    }

    /// As `PassLevels::cut`; the rows below `n` also keep their paint.
    pub fn cut(&mut self, rows: &crate::row_set::RowSet, n: usize) {
        self.hits.truncate(self.hits.partition_point(|&r| r < n));
        self.done = self.done.min(rows.partition_point(n));
        self.last = self.done.checked_sub(1).and_then(|i| rows.get(i));
    }

    fn extend_rows(&mut self, rows: &crate::row_set::RowSet, total: usize, hit: impl Fn(usize) -> Option<bool>) -> bool {
        for (i, r) in (self.done..).zip(rows.iter_from_pos(self.done)) {
            if r >= total {
                break;
            }
            match hit(r) {
                Some(true) => self.hits.push(r),
                Some(false) => {}
                None => break,
            }
            self.done = i + 1;
            self.last = Some(r);
        }
        true
    }

    /// How many passing rows are counted.
    pub fn done(&self) -> usize {
        self.done
    }

    /// The hits in each of `stretches` stretches of `total` rows.
    pub fn stretches(&self, total: usize, stretches: usize) -> Vec<u32> {
        count_by_prefix(0..total, stretches, |r| self.hits.partition_point(|x| *x < r))
    }
}

/// The rows a pinned Highlight Rule painted among all rows (no Filter), as running totals: a
/// Live batch reads the bytes of the rows it added. A total per 64 rows, not
/// one per row nor the rows themselves: 1/16 of a byte a row, however many rows are painted, and
/// a count over a stretch reads at most a block at each of its ends. Equals `count_pinned` over
/// the same bytes, in any number of stretches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintHits {
    /// The hits in the first `i` blocks, at `i`. Whole blocks only: the rows after them are read
    /// when the stretches are counted, and again when their block is full.
    before: Vec<u32>,
    /// Which bytes are hits.
    keep: [bool; 256],
}

impl PaintHits {
    const BLOCK: usize = 64;

    /// Nothing counted yet, for the rules at the places `pinned`.
    pub fn new(pinned: &[u8]) -> Self {
        PaintHits { before: vec![0], keep: keep_of(pinned) }
    }

    /// How many rows are counted (whole blocks).
    pub fn done(&self) -> usize {
        (self.before.len() - 1) * Self::BLOCK
    }

    /// Counts the rows of `paints` after those counted, and says how many it read. The caller
    /// knows that the bytes of the rows counted are as they were (else `cut`, or `new`). None,
    /// and nothing changed, when `paints` has fewer rows than were counted: count again.
    pub fn extend(&mut self, paints: &[u8]) -> Option<usize> {
        let new = paints.get(self.done()..)?;
        let mut hits = self.before[self.before.len() - 1];
        for block in new.chunks_exact(Self::BLOCK) {
            hits += self.hits_in(block);
            self.before.push(hits);
        }
        #[cfg(feature = "testing")]
        lane_probe::hits(new.len());
        Some(new.len())
    }

    /// Rows from `n` on moved (`Space::rows_shared_with`): their counts go.
    pub fn cut(&mut self, n: usize) {
        self.before.truncate(n / Self::BLOCK + 1);
    }

    /// The hits in each of `stretches` stretches of the rows of `paints`, the bytes counted last.
    pub fn stretches(&self, paints: &[u8], stretches: usize) -> Vec<u32> {
        count_by_prefix(0..paints.len(), stretches, |r| {
            let block = (r / Self::BLOCK).min(self.before.len() - 1);
            (self.before[block] + self.hits_in(&paints[block * Self::BLOCK..r])) as usize
        })
    }

    fn hits_in(&self, paints: &[u8]) -> u32 {
        paints.iter().filter(|b| self.keep[**b as usize]).count() as u32
    }
}

/// Which bytes of a paint are places in `pinned`.
fn keep_of(pinned: &[u8]) -> [bool; 256] {
    let mut keep = [false; 256];
    for p in pinned {
        keep[*p as usize] = true;
    }
    keep
}

pub fn count_rows(rows: impl Iterator<Item = usize>, total: usize, stretches: usize) -> Vec<u32> {
    let mut out = vec![0u32; stretches];
    if stretches == 0 {
        return out;
    }
    for r in rows.filter(|r| *r < total) {
        out[stretch_of(r, total, stretches)] += 1;
    }
    out
}

/// Of the bytes `paints` (one per row, the place of the rule that won the row,
/// from 1; 0 none), those in `pinned` (places) counted into stretches over `range`.
pub fn count_pinned(paints: &[u8], pinned: &[u8], range: Range<usize>, stretches: usize) -> Vec<u32> {
    let end = range.end.min(paints.len());
    let range = range.start.min(end)..end;
    let mut out = vec![0u32; stretches];
    if stretches == 0 || pinned.is_empty() {
        return out;
    }
    let keep = keep_of(pinned);
    let len = range.len();
    for (i, byte) in paints[range.clone()].iter().enumerate() {
        if keep[*byte as usize] {
            out[stretch_of(i, len, stretches)] += 1;
        }
    }
    out
}

/// The row at height `y` of a ruler `height` tall, over `rows` rows.
pub fn row_at(y: f32, height: f32, rows: usize) -> usize {
    if rows == 0 || height <= 0.0 {
        return 0;
    }
    let f = (y / height).clamp(0.0, 1.0);
    ((f * rows as f32) as usize).min(rows - 1)
}

/// Where a row is on a ruler `height` tall, over `rows` rows.
#[cfg(test)]
pub fn y_of(row: usize, height: f32, rows: usize) -> f32 {
    if rows == 0 {
        return 0.0;
    }
    row as f32 / rows as f32 * height
}

/// The Marker a click at `y` takes: the nearest of `marker_ys` (heights of the
/// stripes) within `tol` pixels, as its index; None when none is near.
#[cfg(test)]
pub fn snap_marker(y: f32, marker_ys: &[f32], tol: f32) -> Option<usize> {
    marker_ys
        .iter()
        .enumerate()
        .map(|(i, m)| (i, (m - y).abs()))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

// ---- The Lens ----------------------------------------------------------

/// A window of this many rows or fewer is shown row by row (Narrow); a larger
/// one in stretches (Wide).
pub const NARROW_MAX: usize = 300;
/// The Wide Lens shows its window in this many small stretches.
pub const LENS_STRETCHES: usize = 30;
/// The window a Lens opens at, as a share of the rows.
pub const WINDOW_SHARE: f32 = 0.06;
/// The widest a window gets, as a share of the rows (so a hover costs a bounded read).
pub const WINDOW_MAX_SHARE: f32 = 0.10;
/// The narrowest, in rows.
pub const WINDOW_MIN: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LensMode {
    Wide,
    Narrow,
}

/// The mode a window of `len` rows is shown in.
pub fn mode(len: usize) -> LensMode {
    if len <= NARROW_MAX { LensMode::Narrow } else { LensMode::Wide }
}

/// The widest a window can get over `rows` rows.
pub fn window_max(rows: usize) -> usize {
    let wide = ((rows as f32 * WINDOW_MAX_SHARE) as usize).max(NARROW_MAX + 1);
    wide.min(rows)
}

/// The window a Lens opens at: 6% of the rows, but always a Wide one if the
/// file has the rows for it.
pub fn window_default(rows: usize) -> usize {
    let w = ((rows as f32 * WINDOW_SHARE) as usize).max(NARROW_MAX + 1);
    w.min(window_max(rows)).min(rows)
}

/// A window of `size` rows around `center`, kept inside `0..rows`: it
/// slides at either end rather than shrink.
pub fn window(center: usize, rows: usize, size: usize) -> Range<usize> {
    let size = size.min(rows);
    let start = center.saturating_sub(size / 2).min(rows - size);
    start..start + size
}

/// The size of the window after `clicks` of wheel (positive: a wider window,
/// each click a half again), kept between `WINDOW_MIN` and `window_max`.
pub fn zoom(size: usize, clicks: i32, rows: usize) -> usize {
    let mut s = size.max(1) as f32;
    for _ in 0..clicks.unsigned_abs().min(64) {
        s = if clicks > 0 { s * 1.5 } else { s / 1.5 };
    }
    let hi = window_max(rows).max(WINDOW_MIN.min(rows));
    let lo = WINDOW_MIN.min(rows);
    (s.round() as usize).clamp(lo, hi.max(lo))
}

/// The row a click at fraction `f` (0..1) down a Lens's body of `window`
/// takes: in Narrow the row under the pointer, in Wide the first row of the
/// small stretch under it.
#[cfg(test)]
pub fn lens_target(f: f32, window: &Range<usize>) -> usize {
    let len = window.len();
    if len == 0 {
        return window.start;
    }
    let f = f.clamp(0.0, 0.999_999);
    match mode(len) {
        LensMode::Narrow => window.start + (f * len as f32) as usize,
        LensMode::Wide => {
            let b = (f * LENS_STRETCHES as f32) as usize;
            stretch_start(b, window, LENS_STRETCHES)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not a gate: what the ruler's lanes cost to read a wide Filter's 980,000 rows (ticket 12).
    /// `cargo test --release -p log_core --lib ruler::tests::wide_lane_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn wide_lane_cost() {
        use crate::row_set::RowSet;
        let level = |r: usize| if r % 50 == 0 { 2 } else { 0 };
        let rows = RowSet::from((0..1_000_000usize).filter(|r| r % 50 != 7).collect::<Vec<_>>());
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let l = PassLevels::from_rows(&rows, 1_000_000, level);
            let a = t.elapsed();
            let t = std::time::Instant::now();
            let h = PassHits::from_rows(&rows, 1_000_000, |r| Some(r % 25 == 0));
            println!("Level lane {a:?} ({} read), Highlight lane {:?} ({} read)", l.done(), t.elapsed(), h.done());
        }
    }

    #[test]
    fn pass_levels_grown_batch_by_batch_equal_a_full_count() {
        use crate::row_set::RowSet;
        let level = |r: usize| match r % 7 {
            0 => 2,
            3 => 1,
            _ => 0,
        };
        let passing: Vec<usize> = (0..5000).filter(|r| r % 3 != 1).collect();
        let mut grown = PassLevels::default();
        for (cut, total) in [(0usize, 0usize), (100, 150), (101, 160), (2500, 4000), (passing.len(), 5000)] {
            let rows = RowSet::from(passing[..cut].to_vec());
            assert!(grown.extend(&rows, total, level), "a set grown at its end extends");
            let full = PassLevels::from_rows(&rows, total, level);
            for n in [1usize, 8, 37, 180, 1024] {
                let want = count_levels((0..rows.len()).filter_map(|i| rows.get(i)), total, n, level);
                assert_eq!(grown.stretches(total, n), want, "{cut} rows, {n} stretches");
                assert_eq!(full.stretches(total, n), want);
            }
        }
    }

    #[test]
    fn pass_hits_grown_batch_by_batch_equal_a_full_count() {
        use crate::row_set::RowSet;
        let hit = |r: usize| Some(r % 5 == 0 || r % 11 == 0);
        let passing: Vec<usize> = (0..5000).filter(|r| r % 3 != 1).collect();
        let mut grown = PassHits::default();
        for (cut, total) in [(0usize, 0usize), (100, 150), (101, 160), (2500, 4000), (passing.len(), 5000)] {
            let rows = RowSet::from(passing[..cut].to_vec());
            assert!(grown.extend(&rows, total, hit), "a set grown at its end extends");
            let full = PassHits::from_rows(&rows, total, hit);
            for n in [1usize, 8, 37, 180, 1024] {
                let want = count_rows((0..rows.len()).filter_map(|i| rows.get(i)).filter(|r| hit(*r) == Some(true)), total, n);
                assert_eq!(grown.stretches(total, n), want, "{cut} rows, {n} stretches");
                assert_eq!(full.stretches(total, n), want);
            }
        }
        assert!(grown.stretches(5000, 8).iter().sum::<u32>() > 0, "not vacuous");
    }

    #[test]
    fn pass_hits_refuse_a_set_that_is_not_the_one_counted_grown() {
        use crate::row_set::RowSet;
        let hit = |r: usize| Some(r % 2 == 0);
        let mut p = PassHits::from_rows(&RowSet::from(vec![0, 2, 4, 6]), 10, hit);
        assert!(!p.extend(&RowSet::from(vec![0, 2]), 10, hit), "fewer rows");
        assert!(!p.extend(&RowSet::from(vec![1, 2, 3, 5, 6]), 10, hit), "the last counted row moved");
        assert_eq!(p.done(), 4);
    }

    #[test]
    fn pass_hits_wait_for_rows_without_a_paint_yet_and_past_the_total() {
        use crate::row_set::RowSet;
        let rows = RowSet::from(vec![1, 5, 9]);
        // Paints cover rows 0..6 only.
        let mut p = PassHits::from_rows(&rows, 10, |r| (r < 6).then_some(true));
        assert_eq!(p.done(), 2);
        assert!(p.extend(&rows, 10, |_| Some(true)));
        assert_eq!(p.done(), 3);
        assert_eq!(p.stretches(10, 1), vec![3]);
        let q = PassHits::from_rows(&rows, 6, |_| Some(true));
        assert_eq!(q.done(), 2, "row 9 is past the total");
    }

    #[test]
    fn paint_hits_grown_batch_by_batch_equal_a_full_count() {
        let paints: Vec<u8> = (0..5000usize).map(|r| if r % 11 == 0 { 2 } else { (r % 5) as u8 }).collect();
        let pinned = [2u8, 4];
        let mut grown = PaintHits::new(&pinned);
        // Batches that end inside a block, at its edge, and that fill none.
        for total in [0usize, 1, 63, 64, 65, 150, 160, 4000, 4992, 5000] {
            let now = &paints[..total];
            assert!(grown.extend(now).is_some(), "bytes grown at their end extend");
            for n in [0usize, 1, 8, 37, 180, 1024] {
                assert_eq!(grown.stretches(now, n), count_pinned(now, &pinned, 0..total, n), "{total} rows, {n} stretches");
            }
        }
        assert!(grown.stretches(&paints, 8).iter().sum::<u32>() > 0, "not vacuous");
    }

    #[test]
    fn paint_hits_read_about_the_rows_of_the_batch() {
        let paints = vec![1u8; 101_000];
        let mut p = PaintHits::new(&[1]);
        assert_eq!(p.extend(&paints[..100_000]), Some(100_000));
        let read = p.extend(&paints).unwrap();
        assert!((1_000..1_000 + PaintHits::BLOCK).contains(&read), "{read} rows read for a batch of 1,000");
    }

    #[test]
    fn paint_hits_refuse_fewer_rows_than_counted() {
        let mut p = PaintHits::new(&[1]);
        p.extend(&[1; 200]);
        let before = p.clone();
        assert_eq!(p.extend(&[1; 100]), None, "trimmed: count again");
        assert_eq!(p, before);
    }

    #[test]
    fn paint_hits_cut_where_rows_moved_equal_a_full_count() {
        let old: Vec<u8> = (0..1000usize).map(|r| (r % 3) as u8).collect();
        for n in [0usize, 1, 64, 500, 999, 1000, usize::MAX] {
            let mut p = PaintHits::new(&[1]);
            p.extend(&old);
            // Rows from `n` on are others now, and more.
            let new: Vec<u8> = (0..1100usize).map(|r| if r < n.min(1000) { old[r] } else { (r % 2) as u8 }).collect();
            p.cut(n);
            assert!(p.extend(&new).is_some());
            assert_eq!(p.stretches(&new, 37), count_pinned(&new, &[1], 0..new.len(), 37), "cut at {n}");
        }
    }

    #[test]
    fn pass_levels_refuse_a_set_that_is_not_the_one_counted_grown() {
        use crate::row_set::RowSet;
        let level = |r: usize| if r % 2 == 0 { 2 } else { 0 };
        let mut p = PassLevels::from_rows(&RowSet::from(vec![0, 2, 4, 6]), 10, level);
        assert!(!p.extend(&RowSet::from(vec![0, 2]), 10, level), "fewer rows");
        assert!(!p.extend(&RowSet::from(vec![1, 2, 3, 5, 6]), 10, level), "the last counted row moved");
        assert_eq!(p.done(), 4);
    }

    #[test]
    fn counts_cut_where_late_rows_merged_in_equal_a_full_count() {
        use crate::row_set::RowSet;
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n.max(1) as u64) as usize
        };
        // Row i: its level (0..3), whether it passes, whether a pinned rule painted it.
        let mut lines: Vec<(u8, bool, bool)> = Vec::new();
        let (mut levels, mut hits) = (PassLevels::default(), PassHits::default());
        for batch in 0..300 {
            // Late lines go in up to 20 rows above the end: rows `..n` stay.
            let n = lines.len() - next(21).min(lines.len());
            let held = lines.len();
            let mut tail = lines.split_off(n).into_iter();
            for _ in 0..next(12) + held - n {
                let old = (next(3) != 0).then(|| tail.next()).flatten();
                let new = (next(3) as u8, next(2) == 0, next(3) == 0);
                lines.push(old.unwrap_or(new));
            }
            lines.extend(tail);
            let rows = RowSet::from(lines.iter().enumerate().filter(|l| l.1.1).map(|l| l.0).collect::<Vec<_>>());
            let level = |r: usize| lines[r].0;
            let hit = |r: usize| lines.get(r).map(|l| l.2);
            let total = lines.len();
            levels.cut(&rows, n);
            hits.cut(&rows, n);
            assert!(levels.extend(&rows, total, level) && hits.extend(&rows, total, hit), "batch {batch}");
            assert_eq!(levels.stretches(total, 37), PassLevels::from_rows(&rows, total, level).stretches(total, 37), "batch {batch}");
            assert_eq!(hits.stretches(total, 37), PassHits::from_rows(&rows, total, hit).stretches(total, 37), "batch {batch}");
        }
    }

    #[test]
    fn a_cut_leaves_the_rows_above_it_counted() {
        use crate::row_set::RowSet;
        for held in [1_000usize, 100_000] {
            let rows = RowSet::from((0..held).collect::<Vec<_>>());
            let mut p = PassLevels::from_rows(&rows, held, |_| 2);
            p.cut(&rows, held - 50);
            assert_eq!(p.done(), held - 50, "only 50 rows to read again");
        }
    }

    #[test]
    fn pass_levels_wait_for_rows_past_the_total() {
        use crate::row_set::RowSet;
        let level = |_| 2;
        let rows = RowSet::from(vec![1, 5, 9]);
        let mut p = PassLevels::from_rows(&rows, 6, level);
        assert_eq!(p.done(), 2);
        assert!(p.extend(&rows, 10, level));
        assert_eq!(p.done(), 3);
        assert_eq!(p.stretches(10, 1).1, [3, 0]);
    }


    #[test]
    fn stretches_follow_the_height_within_bounds() {
        assert_eq!(stretches_for_height(360.0), 180);
        assert_eq!(stretches_for_height(720.0), 360);
        assert_eq!(stretches_for_height(0.0), MIN_STRETCHES);
        assert_eq!(stretches_for_height(f32::NAN), MIN_STRETCHES);
        assert_eq!(stretches_for_height(100_000.0), MAX_STRETCHES);
    }

    #[test]
    fn a_stretch_with_rows_is_never_blank_and_the_fullest_is_darkest() {
        assert_eq!(step(0, 400), 0);
        assert_eq!(step(1, 400), 1, "a lone error still shows");
        assert_eq!(step(400, 400), STEPS);
        assert_eq!(step(5, 0), 0);
        let s = steps_of(&[0, 1, 400]);
        assert_eq!(s, vec![0, 1, STEPS]);
        assert!(step(200, 400) > step(1, 400) && step(200, 400) < step(400, 400));
    }

    #[test]
    fn a_few_more_rows_leave_most_stretches_in_their_step() {
        // A Live batch adds 3 rows to a stretch of 400 of a lane whose fullest is 400.
        let before: Vec<u8> = (1..=50).map(|c| step(c * 8, 400)).collect();
        let after: Vec<u8> = (1..=50).map(|c| step(c * 8 + 3, 403)).collect();
        let same = before.iter().zip(&after).filter(|(a, b)| a == b).count();
        assert!(same >= 40, "{same} of 50 stretches kept their step");
    }

    #[test]
    fn rows_are_counted_into_stretches_by_prefix() {
        // 1,000 rows, a set that holds every 10th: 100 in all, 10 per stretch of 100.
        let set: Vec<usize> = (0..1000).step_by(10).collect();
        let before = |r: usize| set.partition_point(|x| *x < r);
        let c = count_by_prefix(0..1000, 10, before);
        assert_eq!(c, vec![10; 10]);
        assert_eq!(c.iter().sum::<u32>(), 100);
    }

    #[test]
    fn a_range_not_from_zero_is_counted_the_same_way() {
        let set: Vec<usize> = (500..600).collect();
        let before = |r: usize| set.partition_point(|x| *x < r);
        let c = count_by_prefix(400..700, 3, before);
        assert_eq!(c, vec![0, 100, 0]);
    }

    #[test]
    fn counting_row_by_row_agrees_with_counting_by_prefix() {
        let set: Vec<usize> = (0..997).filter(|r| r % 7 == 0 || r % 31 == 0).collect();
        let before = |r: usize| set.partition_point(|x| *x < r);
        assert_eq!(count_rows(set.iter().copied(), 997, 50), count_by_prefix(0..997, 50, before));
    }

    #[test]
    fn five_million_rows_make_the_stretches_the_height_asks_for() {
        let rows = 5_000_000;
        let c = count_by_prefix(0..rows, 180, |r| r);
        assert_eq!(c.len(), 180);
        assert!(c.iter().all(|n| (27_000..28_500).contains(n)), "{:?}", &c[..3]);
        assert_eq!(stretch_of(rows - 1, rows, 180), 179);
    }

    #[test]
    fn pinned_paints_count_only_the_pinned_rules() {
        // Places 1 and 2 are rules; 3 is another. Pin 2 only.
        let paints: Vec<u8> = (0..100).map(|i| (i % 4) as u8).collect();
        let c = count_pinned(&paints, &[2], 0..100, 4);
        assert_eq!(c.iter().sum::<u32>(), 25);
        assert!(count_pinned(&paints, &[], 0..100, 4).iter().all(|n| *n == 0));
        // A range past the end of the paints does not panic.
        assert_eq!(count_pinned(&paints, &[1], 90..500, 2).iter().sum::<u32>(), 2);
    }

    #[test]
    fn a_window_slides_at_the_ends_and_keeps_its_size() {
        assert_eq!(window(0, 10_000, 600), 0..600);
        assert_eq!(window(9_999, 10_000, 600), 9_400..10_000);
        assert_eq!(window(5_000, 10_000, 600), 4_700..5_300);
        assert_eq!(window(2, 50, 600), 0..50, "a file shorter than the window");
    }

    #[test]
    fn the_lens_opens_wide_when_the_file_has_the_rows_for_it() {
        assert_eq!(window_default(5_000_000), 300_000);
        assert_eq!(mode(window_default(5_000_000)), LensMode::Wide);
        assert_eq!(mode(window_default(3_000)), LensMode::Wide, "6% of 3k is under the Narrow limit: raised");
        assert_eq!(window_default(100), 100);
        assert_eq!(mode(window_default(100)), LensMode::Narrow, "a tiny file has no wider window");
    }

    #[test]
    fn the_wheel_zooms_between_the_modes_and_stays_inside_the_bounds() {
        let rows = 1_000_000;
        let w = window_default(rows);
        assert!(zoom(w, 1, rows) > w);
        let mut s = w;
        for _ in 0..40 {
            s = zoom(s, -1, rows);
        }
        assert_eq!(s, WINDOW_MIN);
        assert_eq!(mode(s), LensMode::Narrow);
        let mut s = w;
        for _ in 0..40 {
            s = zoom(s, 1, rows);
        }
        assert_eq!(s, window_max(rows));
    }

    #[test]
    fn a_click_takes_the_nearest_marker_inside_the_snap_distance() {
        let ys = [10.0, 100.0, 103.0];
        assert_eq!(snap_marker(101.5, &ys, MARKER_SNAP_PX), Some(1), "equally near: the first of them");
        assert_eq!(snap_marker(104.0, &ys, MARKER_SNAP_PX), Some(2));
        assert_eq!(snap_marker(50.0, &ys, MARKER_SNAP_PX), None);
        assert_eq!(snap_marker(12.9, &ys, MARKER_SNAP_PX), Some(0));
        assert_eq!(snap_marker(13.1, &ys, MARKER_SNAP_PX), None);
    }

    #[test]
    fn the_lens_jump_is_the_row_in_narrow_and_the_small_stretch_start_in_wide() {
        let narrow = 1000..1200;
        assert_eq!(lens_target(0.5, &narrow), 1100);
        assert_eq!(lens_target(0.0, &narrow), 1000);
        assert_eq!(lens_target(1.0, &narrow), 1199);
        let wide = 0..3000;
        // 30 small stretches of 100 rows: halfway is the 16th, starting at row 1500.
        assert_eq!(lens_target(0.5, &wide), 1500);
        assert_eq!(lens_target(0.0, &wide), 0);
    }

    #[test]
    fn rows_and_heights_map_back_and_forth() {
        assert_eq!(row_at(180.0, 360.0, 1000), 500);
        assert_eq!(row_at(-5.0, 360.0, 1000), 0);
        assert_eq!(row_at(400.0, 360.0, 1000), 999);
        assert!((y_of(500, 360.0, 1000) - 180.0).abs() < 1e-3);
        assert_eq!(row_at(10.0, 360.0, 0), 0);
    }

    #[test]
    fn levels_are_counted_among_the_rows_a_filter_lets_through() {
        // 100 rows; errors on 5, 6, 55 and warns on 6 (as error), 7, 90; the Filter lets 0..10 and 50..60 through.
        let level = |r: usize| match r {
            5 | 6 | 55 => 2,
            7 | 90 => 1,
            _ => 0,
        };
        let rows = (0..10).chain(50..60);
        let (by, all) = count_levels(rows, 100, 10, level);
        assert_eq!(all, [3, 1], "the error and the warn of 90 are outside");
        assert_eq!(by[0], [2, 1], "rows 0..10: errors 5 and 6, warn 7");
        assert_eq!(by[5], [1, 0], "rows 50..60: error 55");
        assert_eq!(by[9], [0, 0], "the warn on row 90 is not let through");
        // No Filter: every row.
        let (_, every) = count_levels(0..100, 100, 10, level);
        assert_eq!(every, [3, 2]);
        // Rows past the end are ignored; no stretches: nothing.
        assert_eq!(count_levels([5, 500].into_iter(), 100, 10, level).1, [1, 0]);
        assert_eq!(count_levels(0..100, 100, 0, level).1, [0, 0]);
    }
}
